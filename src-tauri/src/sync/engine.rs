//! One sync pass: push the outbox, merge conflicts, pull newer server rows. The DB lock is never
//! held across a network await, so the UI stays responsive while syncing.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::{Map, Value};

use crate::db::{kv_get, kv_set, Db, KvTable};
use crate::error::{AppError, AppResult};
use crate::store::{self, json_to_sql, read_row, Fields};
use crate::sync::entities::{spec, ENTITIES};
use crate::sync::merge::three_way;
use crate::sync::remote::{OpRequest, OpResult, Remote, RemoteError, ServerRow};
use crate::util::{new_id, now_ts};

pub const PUSH_BATCH: i64 = 50;
pub const PULL_PAGE: i64 = 500;
/// Re-read this many sequence values below the cursor: a concurrent transaction can commit a
/// lower server_seq after a higher one became visible. Re-applying is idempotent.
pub const PULL_OVERLAP: i64 = 200;

#[derive(Debug, Default, PartialEq)]
pub struct SyncReport {
    pub pushed: i32,
    pub conflicts: i32,
    pub rejected: i32,
    pub pulled: i32,
}

pub fn to_app(e: RemoteError) -> AppError {
    match e {
        RemoteError::Offline(m) => AppError::Offline(m),
        RemoteError::Unauthorized => AppError::Auth("session expired".into()),
        RemoteError::Server(m) => AppError::Sync(m),
    }
}

/// Attaches this device's local data to an account. A device's data belongs to one account.
pub fn link_account(conn: &Connection, user_id: &str, email: &str) -> AppResult<()> {
    match kv_get(conn, KvTable::Meta, "linked_user_id")? {
        Some(existing) if existing != user_id => {
            let other = kv_get(conn, KvTable::Meta, "sync_email")?.unwrap_or_else(|| "another account".into());
            Err(AppError::Auth(format!(
                "This device's data is linked to {other}. Sign in with that account, or export a backup and restore it after signing out."
            )))
        }
        _ => {
            kv_set(conn, KvTable::Meta, "linked_user_id", user_id)?;
            kv_set(conn, KvTable::Meta, "sync_email", email)?;
            conn.execute("UPDATE outbox SET user_id = ?1 WHERE user_id IS NULL", [user_id])?;
            Ok(())
        }
    }
}

pub fn recover_inflight(conn: &Connection) -> AppResult<()> {
    conn.execute("UPDATE outbox SET status = 'pending' WHERE status = 'inflight'", [])?;
    Ok(())
}

struct Pending {
    op_id: String,
    entity: String,
    entity_id: String,
    op: String,
    payload: Fields,
    base: Fields,
    base_version: Option<i64>,
}

/// op_id, entity, entity_id, op, payload JSON, base JSON, base_version
type RawOp = (String, String, String, String, String, String, Option<i64>);

fn take_batch(tx: &Transaction, user_id: &str) -> AppResult<Vec<Pending>> {
    let mut st = tx.prepare(
        "SELECT op_id, entity, entity_id, op, payload, base, base_version FROM outbox
         WHERE status = 'pending' AND user_id = ?1 ORDER BY created_at LIMIT ?2",
    )?;
    let rows: Vec<RawOp> = st
        .query_map(params![user_id, PUSH_BATCH], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))
        })?
        .collect::<Result<_, _>>()?;
    drop(st);
    let mut out = Vec::new();
    for (op_id, entity, entity_id, op, payload, base, base_version) in rows {
        tx.execute("UPDATE outbox SET status = 'inflight', attempts = attempts + 1 WHERE op_id = ?1", [&op_id])?;
        out.push(Pending {
            op_id,
            entity,
            entity_id,
            op,
            payload: serde_json::from_str(&payload)?,
            base: serde_json::from_str(&base)?,
            base_version,
        });
    }
    Ok(out)
}

fn mark(tx: &Transaction, op_id: &str, status: &str, err: Option<&str>) -> AppResult<()> {
    tx.execute(
        "UPDATE outbox SET status = ?1, last_error = ?2, updated_at = ?3 WHERE op_id = ?4",
        params![status, err, now_ts(), op_id],
    )?;
    Ok(())
}

fn set_version(tx: &Transaction, entity: &str, id: &str, old: Option<i64>, version: i64) -> AppResult<()> {
    let Some(e) = spec(entity) else { return Ok(()) };
    tx.execute(
        &format!("UPDATE {} SET version = MAX(COALESCE(version, 0), ?1) WHERE id = ?2", e.name),
        params![version, id],
    )?;
    // Edits made while this op was in flight were based on the old version.
    tx.execute(
        "UPDATE outbox SET base_version = ?1 WHERE entity = ?2 AND entity_id = ?3 AND status = 'pending' AND base_version IS ?4",
        params![version, entity, id, old],
    )?;
    Ok(())
}

fn record_conflict(tx: &Transaction, entity: &str, id: &str, field: &str, local: &Value, server: &Value) -> AppResult<()> {
    tx.execute(
        "INSERT INTO sync_conflicts (id, entity, entity_id, field, local_value, server_value, detected_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![new_id(), entity, id, field, local.to_string(), server.to_string(), now_ts()],
    )?;
    Ok(())
}

/// Writes a server row into SQLite (insert or update), unqueued.
pub fn write_server_row(tx: &Transaction, row: &ServerRow) -> AppResult<bool> {
    let Some(e) = spec(&row.entity) else {
        tracing::warn!(entity = %row.entity, "skipping unknown entity from server");
        return Ok(false);
    };
    let data: Fields = row.data.iter().filter(|(k, _)| e.fields.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    if store::exists(tx, e.name, &row.id)? {
        store::write_fields(tx, e, &row.id, &data)?;
        tx.execute(
            &format!("UPDATE {} SET version = ?1, deleted_at = ?2 WHERE id = ?3", e.name),
            params![row.version, row.deleted_at, row.id],
        )?;
    } else {
        let mut data = data;
        data.entry("created_at").or_insert_with(|| Value::String(now_ts()));
        let cols: Vec<&String> = data.keys().collect();
        let sql = format!(
            "INSERT INTO {} (id, version, deleted_at, updated_at, {}) VALUES (?1, ?2, ?3, ?4, {})",
            e.name,
            cols.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", "),
            (0..cols.len()).map(|i| format!("?{}", i + 5)).collect::<Vec<_>>().join(", ")
        );
        let mut values = vec![
            rusqlite::types::Value::Text(row.id.clone()),
            rusqlite::types::Value::Integer(row.version),
            row.deleted_at.clone().map(rusqlite::types::Value::Text).unwrap_or(rusqlite::types::Value::Null),
            rusqlite::types::Value::Text(now_ts()),
        ];
        values.extend(data.values().map(json_to_sql));
        if let Err(err) = tx.execute(&sql, rusqlite::params_from_iter(values)) {
            // A row this schema version cannot hold (e.g. missing required field) is skipped, not fatal.
            tracing::warn!(entity = %row.entity, id = %row.id, %err, "could not insert server row");
            return Ok(false);
        }
    }
    after_apply(tx, &row.entity, &row.id, &row.data)?;
    Ok(true)
}

fn after_apply(tx: &Transaction, entity: &str, id: &str, data: &Map<String, Value>) -> AppResult<()> {
    match entity {
        "dsa_problems" => {
            crate::services::dsa::recompute(tx, id)?;
        }
        "dsa_attempts" => {
            if let Some(pid) = data.get("problem_id").and_then(Value::as_str) {
                crate::services::dsa::recompute(tx, pid)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn other_pending_payloads(tx: &Transaction, entity: &str, id: &str, except: &str) -> AppResult<Fields> {
    let mut st = tx.prepare(
        "SELECT payload FROM outbox WHERE entity = ?1 AND entity_id = ?2 AND status = 'pending' AND op_id != ?3 ORDER BY created_at",
    )?;
    let mut merged = Fields::new();
    for p in st.query_map(params![entity, id, except], |r| r.get::<_, String>(0))? {
        let f: Fields = serde_json::from_str(&p?)?;
        merged.extend(f);
    }
    Ok(merged)
}

fn enqueue_raw(tx: &Transaction, user_id: &str, op: &Pending, kind: &str, payload: &Fields, base: &Fields, base_version: i64) -> AppResult<()> {
    tx.execute(
        "INSERT INTO outbox (op_id, user_id, entity, entity_id, op, payload, base, base_version, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![
            new_id(), user_id, op.entity, op.entity_id, kind,
            Value::Object(payload.clone()).to_string(), Value::Object(base.clone()).to_string(),
            base_version, now_ts()
        ],
    )?;
    Ok(())
}

/// Resolves a push conflict per the documented policy (docs/sync.md).
fn resolve_conflict(tx: &Transaction, user_id: &str, op: &Pending, server: &ServerRow) -> AppResult<i32> {
    let server_data = Value::Object(server.data.clone());
    let mut conflicts = 0;
    if op.op == "delete" {
        // The user deleted it: the delete still happens, the server's newer copy is kept as a
        // conflict so it can be restored.
        record_conflict(tx, &op.entity, &op.entity_id, "*", &Value::String("deleted".into()), &server_data)?;
        enqueue_raw(tx, user_id, op, "delete", &op.payload, &Fields::new(), server.version)?;
        set_version(tx, &op.entity, &op.entity_id, op.base_version, server.version)?;
        return Ok(1);
    }
    let others = other_pending_payloads(tx, &op.entity, &op.entity_id, &op.op_id)?;
    if server.deleted_at.is_some() {
        // Deleted elsewhere: stays deleted; the local edit is kept for a one-click restore.
        record_conflict(tx, &op.entity, &op.entity_id, "*", &Value::Object(op.payload.clone()), &server_data)?;
        write_server_row(tx, server)?;
        return Ok(1);
    }
    let outcome = three_way(&op.payload, &op.base, &server.data);
    for (field, local, srv) in &outcome.conflicts {
        record_conflict(tx, &op.entity, &op.entity_id, field, local, srv)?;
        conflicts += 1;
    }
    write_server_row(tx, server)?;
    let mut keep_local = outcome.push.clone();
    keep_local.extend(others);
    if let Some(e) = spec(&op.entity) {
        store::write_fields(tx, e, &op.entity_id, &keep_local)?;
    }
    if !outcome.push.is_empty() {
        let base: Fields = outcome.push.keys().map(|k| (k.clone(), server.data.get(k).cloned().unwrap_or(Value::Null))).collect();
        enqueue_raw(tx, user_id, op, "upsert", &outcome.push, &base, server.version)?;
    }
    tx.execute(
        "UPDATE outbox SET base_version = ?1 WHERE entity = ?2 AND entity_id = ?3 AND status = 'pending' AND op_id != ?4",
        params![server.version, op.entity, op.entity_id, op.op_id],
    )?;
    Ok(conflicts)
}

fn apply_results(db: &Db, user_id: &str, batch: &[Pending], results: Vec<OpResult>, report: &mut SyncReport) -> AppResult<()> {
    db.tx(|tx| {
        for op in batch {
            let Some(r) = results.iter().find(|r| r.op_id == op.op_id) else {
                mark(tx, &op.op_id, "pending", Some("no result returned"))?;
                continue;
            };
            match r.status.as_str() {
                "applied" | "duplicate" => {
                    if let Some(v) = r.version {
                        set_version(tx, &op.entity, &op.entity_id, op.base_version, v)?;
                    }
                    mark(tx, &op.op_id, "done", None)?;
                    report.pushed += 1;
                }
                "conflict" => {
                    let server = r.row.as_ref().ok_or_else(|| AppError::Sync("conflict without server row".into()))?;
                    report.conflicts += resolve_conflict(tx, user_id, op, server)?;
                    mark(tx, &op.op_id, "done", Some("merged after conflict"))?;
                }
                _ => {
                    let reason = r.reason.clone().unwrap_or_else(|| "rejected by server".into());
                    mark(tx, &op.op_id, "failed", Some(&reason))?;
                    report.rejected += 1;
                }
            }
        }
        Ok(())
    })
}

pub async fn push<R: Remote>(db: &Db, remote: &R, token: &str, user_id: &str, report: &mut SyncReport) -> AppResult<()> {
    loop {
        let batch = db.tx(|tx| take_batch(tx, user_id))?;
        if batch.is_empty() {
            return Ok(());
        }
        let ops: Vec<OpRequest> = batch
            .iter()
            .map(|p| OpRequest {
                op_id: p.op_id.clone(),
                entity: p.entity.clone(),
                id: p.entity_id.clone(),
                op: p.op.clone(),
                patch: p.payload.clone(),
                base_version: p.base_version,
            })
            .collect();
        match remote.apply_ops(token, ops).await {
            Ok(results) => apply_results(db, user_id, &batch, results, report)?,
            Err(e) => {
                let msg = format!("{e:?}");
                db.tx(|tx| {
                    for p in &batch {
                        mark(tx, &p.op_id, "pending", Some(&msg))?;
                    }
                    Ok(())
                })?;
                return Err(to_app(e));
            }
        }
    }
}

fn has_unpushed(conn: &Connection, entity: &str, id: &str) -> AppResult<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM outbox WHERE entity = ?1 AND entity_id = ?2 AND status IN ('pending','inflight') LIMIT 1",
            params![entity, id],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

pub async fn pull<R: Remote>(db: &Db, remote: &R, token: &str, report: &mut SyncReport) -> AppResult<()> {
    let cursor: i64 = db.read(|c| Ok(kv_get(c, KvTable::Meta, "last_server_seq")?.and_then(|s| s.parse().ok()).unwrap_or(0)))?;
    let mut after = (cursor - PULL_OVERLAP).max(0);
    let mut max_seen = cursor;
    loop {
        let rows = remote.pull(token, after, PULL_PAGE).await.map_err(to_app)?;
        let n = rows.len() as i64;
        db.tx(|tx| {
            for row in &rows {
                max_seen = max_seen.max(row.server_seq);
                let Some(e) = spec(&row.entity) else { continue };
                let local = read_row(tx, e.name, &row.id, &[])?;
                if local.as_ref().is_some_and(|(_, v, _)| v.is_some_and(|v| v >= row.version)) {
                    continue;
                }
                if has_unpushed(tx, e.name, &row.id)? {
                    continue; // the push will meet this version as a conflict and merge
                }
                if write_server_row(tx, row)? {
                    report.pulled += 1;
                }
            }
            kv_set(tx, KvTable::Meta, "last_server_seq", &max_seen.to_string())
        })?;
        match rows.last() {
            Some(last) if n == PULL_PAGE => after = last.server_seq,
            _ => return Ok(()),
        }
    }
}

pub async fn sync_once<R: Remote>(db: &Db, remote: &R, token: &str, user_id: &str) -> AppResult<SyncReport> {
    let mut report = SyncReport::default();
    db.read(recover_inflight)?;
    push(db, remote, token, user_id, &mut report).await?;
    pull(db, remote, token, &mut report).await?;
    db.read(|c| kv_set(c, KvTable::Meta, "last_sync_at", &now_ts()))?;
    Ok(report)
}

/// Prunes finished outbox rows older than 30 days.
pub fn prune(conn: &Connection) -> AppResult<()> {
    conn.execute(
        "DELETE FROM outbox WHERE status = 'done' AND updated_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-30 days')",
        [],
    )?;
    Ok(())
}

pub fn counts(conn: &Connection) -> AppResult<(i32, i32, i32)> {
    Ok(conn.query_row(
        "SELECT (SELECT COUNT(*) FROM outbox WHERE status IN ('pending','inflight')),
                (SELECT COUNT(*) FROM outbox WHERE status = 'failed'),
                (SELECT COUNT(*) FROM sync_conflicts WHERE resolved_at IS NULL)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?)
}

pub fn entity_names() -> Vec<&'static str> {
    ENTITIES.iter().map(|e| e.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields;
    use crate::models::ItemPatch;
    use crate::services::learning;
    use crate::sync::remote::fake::FakeRemote;
    use crate::util::parse_date;

    const U: &str = "user-a";

    fn device() -> Db {
        let db = Db::open_in_memory().unwrap();
        db.read(|c| link_account(c, U, "a@example.com")).unwrap();
        db
    }

    fn item_id(db: &Db) -> String {
        db.read(|c| Ok(c.query_row("SELECT id FROM learning_items WHERE slug = 'java-generics'", [], |r| r.get(0))?)).unwrap()
    }

    fn patch(db: &Db, id: &str, p: ItemPatch) {
        db.tx(|tx| learning::update(tx, id, &p, parse_date("2026-12-05").unwrap())).unwrap();
    }

    fn field(db: &Db, id: &str, col: &str) -> Value {
        db.read(|c| Ok(read_row(c, "learning_items", id, &[col])?.unwrap().0[col].clone())).unwrap()
    }

    #[tokio::test]
    async fn two_devices_edit_different_fields_offline_and_converge() {
        let server = FakeRemote::default();
        let (a, b) = (device(), device());
        let id = item_id(&a);
        patch(&a, &id, ItemPatch { notes: Some("from A".into()), ..Default::default() });
        patch(&b, &id, ItemPatch { mistakes: Some("from B".into()), ..Default::default() });
        sync_once(&a, &server, U, U).await.unwrap();
        let r = sync_once(&b, &server, U, U).await.unwrap();
        assert_eq!(r.conflicts, 0);
        sync_once(&a, &server, U, U).await.unwrap();
        for db in [&a, &b] {
            assert_eq!(field(db, &id, "notes"), "from A");
            assert_eq!(field(db, &id, "mistakes"), "from B");
        }
        assert_eq!(server.row(U, &id).unwrap().version, 2);
    }

    #[tokio::test]
    async fn same_field_conflict_keeps_server_value_and_records_local() {
        let server = FakeRemote::default();
        let (a, b) = (device(), device());
        let id = item_id(&a);
        patch(&a, &id, ItemPatch { notes: Some("A wins the race".into()), ..Default::default() });
        patch(&b, &id, ItemPatch { notes: Some("B was offline".into()), ..Default::default() });
        sync_once(&a, &server, U, U).await.unwrap();
        let r = sync_once(&b, &server, U, U).await.unwrap();
        assert_eq!(r.conflicts, 1);
        assert_eq!(field(&b, &id, "notes"), "A wins the race");
        let (local, open): (String, i32) = b
            .read(|c| Ok(c.query_row("SELECT local_value, (SELECT COUNT(*) FROM sync_conflicts WHERE resolved_at IS NULL) FROM sync_conflicts", [], |r| Ok((r.get(0)?, r.get(1)?)))?))
            .unwrap();
        assert_eq!(local, "\"B was offline\"");
        assert_eq!(open, 1);
    }

    #[tokio::test]
    async fn replay_after_crash_is_idempotent() {
        let server = FakeRemote::default();
        let a = device();
        a.tx(|tx| store::insert(tx, "dsa_problems", "p1", fields! {"title" => "Two Sum", "pattern" => "Hashing", "difficulty" => "easy"})).unwrap();
        // Simulate: server applied the batch, app crashed before marking done.
        let ops = a.tx(|tx| take_batch(tx, U)).unwrap();
        let reqs = ops.iter().map(|p| OpRequest { op_id: p.op_id.clone(), entity: p.entity.clone(), id: p.entity_id.clone(), op: p.op.clone(), patch: p.payload.clone(), base_version: p.base_version }).collect();
        server.apply_ops(U, reqs).await.unwrap();
        let r = sync_once(&a, &server, U, U).await.unwrap();
        assert_eq!(r.pushed, 1, "duplicate result marks the op done");
        assert_eq!(server.row(U, "p1").unwrap().version, 1, "applied exactly once");
        assert_eq!(a.read(counts).unwrap(), (0, 0, 0));
    }

    #[tokio::test]
    async fn delete_versus_edit_is_recorded_and_delete_holds() {
        let server = FakeRemote::default();
        let (a, b) = (device(), device());
        a.tx(|tx| store::insert(tx, "dsa_problems", "p1", fields! {"title" => "LIS", "pattern" => "Dynamic programming", "difficulty" => "medium"})).unwrap();
        sync_once(&a, &server, U, U).await.unwrap();
        sync_once(&b, &server, U, U).await.unwrap();
        a.tx(|tx| store::soft_delete(tx, "dsa_problems", "p1")).unwrap();
        b.tx(|tx| store::update(tx, "dsa_problems", "p1", fields! {"notes" => "patience sort"})).unwrap();
        sync_once(&a, &server, U, U).await.unwrap();
        let r = sync_once(&b, &server, U, U).await.unwrap();
        assert_eq!(r.conflicts, 1);
        let deleted: Option<String> = b.read(|c| Ok(c.query_row("SELECT deleted_at FROM dsa_problems WHERE id = 'p1'", [], |r| r.get(0))?)).unwrap();
        assert!(deleted.is_some());
    }

    #[tokio::test]
    async fn offline_keeps_ops_pending_then_recovers() {
        let server = FakeRemote::default();
        let a = device();
        a.tx(|tx| store::insert(tx, "dsa_problems", "p1", fields! {"title" => "Two Sum", "pattern" => "Hashing", "difficulty" => "easy"})).unwrap();
        *server.offline.lock().unwrap() = true;
        assert!(matches!(sync_once(&a, &server, U, U).await, Err(AppError::Offline(_))));
        assert_eq!(a.read(counts).unwrap().0, 1);
        *server.offline.lock().unwrap() = false;
        sync_once(&a, &server, U, U).await.unwrap();
        assert_eq!(a.read(counts).unwrap().0, 0);
    }

    #[tokio::test]
    async fn account_switch_is_refused_and_ops_stay_scoped() {
        let a = device();
        assert!(a.read(|c| link_account(c, "user-b", "b@example.com")).is_err());
        let fresh = Db::open_in_memory().unwrap();
        fresh.tx(|tx| store::insert(tx, "dsa_problems", "p1", fields! {"title" => "x", "pattern" => "Hashing", "difficulty" => "easy"})).unwrap();
        let unowned: i64 = fresh.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM outbox WHERE user_id IS NULL", [], |r| r.get(0))?)).unwrap();
        assert_eq!(unowned, 1, "work done before sign-in is queued, unowned");
        fresh.read(|c| link_account(c, U, "a@example.com")).unwrap();
        let owned: i64 = fresh.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM outbox WHERE user_id = ?1", [U], |r| r.get(0))?)).unwrap();
        assert_eq!(owned, 1);
    }

    #[tokio::test]
    async fn pulled_attempts_recompute_mastery() {
        let server = FakeRemote::default();
        let (a, b) = (device(), device());
        let today = parse_date("2026-12-05").unwrap();
        let p = a.tx(|tx| crate::services::dsa::create(tx, &crate::models::NewProblem { title: "Two Sum".into(), url: None, platform: None, pattern: "Hashing".into(), difficulty: crate::models::Difficulty::Easy, notes: None }, today)).unwrap();
        a.tx(|tx| crate::services::dsa::log_attempt(tx, &crate::models::NewAttempt { problem_id: p.id.clone(), attempted_on: Some("2026-12-04".into()), minutes: 20, solved: true, hints_used: 1, solution_viewed: false, explained: false, confidence: 3, mistakes: None, insight: None }, today)).unwrap();
        sync_once(&a, &server, U, U).await.unwrap();
        sync_once(&b, &server, U, U).await.unwrap();
        let m: i32 = b.read(|c| Ok(c.query_row("SELECT mastery FROM dsa_problems WHERE id = ?1", [&p.id], |r| r.get(0))?)).unwrap();
        assert_eq!(m, 2);
    }

    #[tokio::test]
    async fn generated_plans_from_two_devices_merge_into_one_day() {
        let server = FakeRemote::default();
        let (a, b) = (device(), device());
        let day = parse_date("2026-12-07").unwrap();
        a.tx(|tx| crate::services::planner::ensure_today(tx, day).map(|_| ())).unwrap();
        b.tx(|tx| crate::services::planner::ensure_today(tx, day).map(|_| ())).unwrap();
        sync_once(&a, &server, U, U).await.unwrap();
        sync_once(&b, &server, U, U).await.unwrap();
        let n = b.read(|c| crate::services::tasks::for_date(c, day)).unwrap().len();
        assert_eq!(n, 3, "same deterministic ids, no duplicates");
    }
}
