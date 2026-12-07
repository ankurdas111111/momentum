//! Generic writes for synced tables. Every domain write goes through here so the row change and
//! its outbox entry commit in the same SQLite transaction (transactional outbox). Table and column
//! names only ever come from the static registry in sync::entities, never from callers' data.

use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::{Map, Value};

use crate::db::{kv_get, KvTable};
use crate::error::{AppError, AppResult};
use crate::sync::entities::{spec, EntitySpec};
use crate::util::{new_id, now_ts};

pub type Fields = Map<String, Value>;

/// Builds a `Fields` map: `fields!{"title" => t, "minutes" => 20}`.
#[macro_export]
macro_rules! fields {
    ($($k:expr => $v:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut m = serde_json::Map::new();
        $( m.insert($k.to_string(), serde_json::json!($v)); )*
        m
    }};
}

fn entity(name: &str) -> AppResult<&'static EntitySpec> {
    spec(name).ok_or_else(|| AppError::Platform(format!("unknown entity {name}")))
}

fn check_fields(e: &EntitySpec, f: &Fields) -> AppResult<()> {
    for k in f.keys() {
        if !e.fields.contains(&k.as_str()) {
            return Err(AppError::Platform(format!("{} has no synced field {k}", e.name)));
        }
    }
    Ok(())
}

pub fn json_to_sql(v: &Value) -> SqlValue {
    match v {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(*b as i64),
        Value::Number(n) => n
            .as_i64()
            .map(SqlValue::Integer)
            .unwrap_or_else(|| SqlValue::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => SqlValue::Text(s.clone()),
        other => SqlValue::Text(other.to_string()),
    }
}

pub fn sql_to_json(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::from(i),
        ValueRef::Real(f) => Value::from(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(_) => Value::Null,
    }
}

/// Synced field values, last server version seen, tombstone.
pub type RowState = (Fields, Option<i64>, Option<String>);

/// Current values of `cols` for one row, plus its version and tombstone.
pub fn read_row(conn: &Connection, entity_name: &str, id: &str, cols: &[&str]) -> AppResult<Option<RowState>> {
    let e = entity(entity_name)?;
    for c in cols {
        if !e.fields.contains(c) {
            return Err(AppError::Platform(format!("{} has no synced field {c}", e.name)));
        }
    }
    let select = if cols.is_empty() { String::new() } else { format!("{}, ", cols.join(", ")) };
    let sql = format!("SELECT {select}version, deleted_at FROM {} WHERE id = ?1", e.name);
    Ok(conn
        .query_row(&sql, [id], |r| {
            let mut m = Fields::new();
            for (i, c) in cols.iter().enumerate() {
                m.insert((*c).to_string(), sql_to_json(r.get_ref(i)?));
            }
            Ok((m, r.get::<_, Option<i64>>(cols.len())?, r.get::<_, Option<String>>(cols.len() + 1)?))
        })
        .optional()?)
}

pub fn all_fields(conn: &Connection, entity_name: &str, id: &str) -> AppResult<Option<Fields>> {
    let e = entity(entity_name)?;
    Ok(read_row(conn, entity_name, id, e.fields)?.map(|(f, _, _)| f))
}

pub fn exists(conn: &Connection, entity_name: &str, id: &str) -> AppResult<bool> {
    let e = entity(entity_name)?;
    Ok(conn
        .query_row(&format!("SELECT 1 FROM {} WHERE id = ?1", e.name), [id], |_| Ok(()))
        .optional()?
        .is_some())
}

/// Inserts a new synced row and queues it for upload.
pub fn insert(tx: &Transaction, entity_name: &str, id: &str, fields: Fields) -> AppResult<()> {
    let e = entity(entity_name)?;
    let mut fields = fields;
    let now = now_ts();
    fields.entry("created_at").or_insert_with(|| Value::String(now.clone()));
    check_fields(e, &fields)?;
    let cols: Vec<&String> = fields.keys().collect();
    let placeholders: Vec<String> = (0..cols.len()).map(|i| format!("?{}", i + 3)).collect();
    let sql = format!(
        "INSERT INTO {} (id, updated_at, {}) VALUES (?1, ?2, {})",
        e.name,
        cols.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", "),
        placeholders.join(", ")
    );
    let mut values: Vec<SqlValue> = vec![SqlValue::Text(id.to_string()), SqlValue::Text(now)];
    values.extend(fields.values().map(json_to_sql));
    tx.execute(&sql, rusqlite::params_from_iter(values))?;
    enqueue(tx, entity_name, id, "upsert", fields, Fields::new(), None)
}

/// Updates synced fields; only fields whose value actually changes are written and queued.
/// Returns false when nothing changed.
pub fn update(tx: &Transaction, entity_name: &str, id: &str, changes: Fields) -> AppResult<bool> {
    let e = entity(entity_name)?;
    check_fields(e, &changes)?;
    let cols: Vec<&str> = changes.keys().map(|k| k.as_str()).collect();
    let (current, version, deleted_at) = read_row(tx, entity_name, id, &cols)?
        .ok_or_else(|| AppError::NotFound(format!("{entity_name} {id}")))?;
    if deleted_at.is_some() {
        return Err(AppError::NotFound(format!("{entity_name} {id}")));
    }
    let mut patch = Fields::new();
    let mut base = Fields::new();
    for (k, v) in changes {
        let old = current.get(&k).cloned().unwrap_or(Value::Null);
        if !same_value(&old, &v) {
            base.insert(k.clone(), old);
            patch.insert(k, v);
        }
    }
    if patch.is_empty() {
        return Ok(false);
    }
    write_fields(tx, e, id, &patch)?;
    if version.is_none() {
        // Never uploaded (seed rows, offline creations): the first upload carries the whole row
        // so the server copy is complete. Unchanged fields have base == value, which the merge
        // treats as "not edited here".
        let full = all_fields(tx, entity_name, id)?.unwrap_or_default();
        let mut full_base = full.clone();
        full_base.extend(base);
        enqueue(tx, entity_name, id, "upsert", full, full_base, version)?;
    } else {
        enqueue(tx, entity_name, id, "upsert", patch, base, version)?;
    }
    Ok(true)
}

/// Soft delete (tombstone) so the delete can sync to other devices.
pub fn soft_delete(tx: &Transaction, entity_name: &str, id: &str) -> AppResult<()> {
    let e = entity(entity_name)?;
    let (_, version, deleted_at) = read_row(tx, entity_name, id, &[])?
        .ok_or_else(|| AppError::NotFound(format!("{entity_name} {id}")))?;
    if deleted_at.is_some() {
        return Ok(());
    }
    let now = now_ts();
    tx.execute(
        &format!("UPDATE {} SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2", e.name),
        params![now, id],
    )?;
    enqueue(tx, entity_name, id, "delete", Fields::new(), Fields::new(), version)
}

/// Undeletes a tombstoned row with new field values and queues a full upsert.
pub fn restore(tx: &Transaction, entity_name: &str, id: &str, fields: Fields) -> AppResult<()> {
    let e = entity(entity_name)?;
    check_fields(e, &fields)?;
    let (_, version, _) = read_row(tx, entity_name, id, &[])?
        .ok_or_else(|| AppError::NotFound(format!("{entity_name} {id}")))?;
    tx.execute(&format!("UPDATE {} SET deleted_at = NULL WHERE id = ?1", e.name), [id])?;
    write_fields(tx, e, id, &fields)?;
    let full = all_fields(tx, entity_name, id)?.unwrap_or_default();
    enqueue(tx, entity_name, id, "upsert", full, Fields::new(), version)
}

/// Writes columns without queuing them (used when applying server rows and merge results).
pub fn write_fields(conn: &Connection, e: &EntitySpec, id: &str, f: &Fields) -> AppResult<()> {
    if f.is_empty() {
        return Ok(());
    }
    let sets: Vec<String> = f.keys().enumerate().map(|(i, k)| format!("{k} = ?{}", i + 3)).collect();
    let sql = format!("UPDATE {} SET updated_at = ?1, {} WHERE id = ?2", e.name, sets.join(", "));
    let mut values: Vec<SqlValue> = vec![SqlValue::Text(now_ts()), SqlValue::Text(id.to_string())];
    values.extend(f.values().map(json_to_sql));
    conn.execute(&sql, rusqlite::params_from_iter(values))?;
    Ok(())
}

fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        // SQLite stores booleans as 0/1
        (Value::Number(n), Value::Bool(x)) | (Value::Bool(x), Value::Number(n)) => n.as_i64() == Some(*x as i64),
        _ => a == b,
    }
}

fn normalise(v: Value) -> Value {
    match v {
        Value::Bool(b) => Value::from(b as i64),
        other => other,
    }
}

/// Queues an operation. Consecutive edits of one row coalesce while the op is still `pending`:
/// newest field values win, the *earliest* base value of each field is kept (3-way merge needs
/// the value the user started from).
fn enqueue(
    tx: &Transaction,
    entity_name: &str,
    entity_id: &str,
    op: &str,
    payload: Fields,
    base: Fields,
    base_version: Option<i64>,
) -> AppResult<()> {
    let payload: Fields = payload.into_iter().map(|(k, v)| (k, normalise(v))).collect();
    let base: Fields = base.into_iter().map(|(k, v)| (k, normalise(v))).collect();
    let now = now_ts();
    let existing: Option<(String, String, String, String)> = tx
        .query_row(
            "SELECT op_id, op, payload, base FROM outbox
             WHERE entity = ?1 AND entity_id = ?2 AND status = 'pending'
             ORDER BY created_at DESC LIMIT 1",
            params![entity_name, entity_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    if let Some((op_id, old_op, old_payload, old_base)) = existing {
        let mut merged: Fields = serde_json::from_str(&old_payload)?;
        let mut merged_base: Fields = serde_json::from_str(&old_base)?;
        for (k, v) in payload {
            merged.insert(k, v);
        }
        for (k, v) in base {
            merged_base.entry(k).or_insert(v);
        }
        // The latest intent wins: delete-then-restore becomes an upsert, edit-then-delete a delete.
        let _ = old_op;
        let new_op = op;
        tx.execute(
            "UPDATE outbox SET op = ?1, payload = ?2, base = ?3, updated_at = ?4 WHERE op_id = ?5",
            params![new_op, Value::Object(merged).to_string(), Value::Object(merged_base).to_string(), now, op_id],
        )?;
        return Ok(());
    }
    let user_id = kv_get(tx, KvTable::Meta, "linked_user_id")?;
    tx.execute(
        "INSERT INTO outbox (op_id, user_id, entity, entity_id, op, payload, base, base_version, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![
            new_id(),
            user_id,
            entity_name,
            entity_id,
            op,
            Value::Object(payload).to_string(),
            Value::Object(base).to_string(),
            base_version,
            now
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn outbox(db: &Db) -> Vec<(String, String, String, Option<i64>)> {
        db.read(|c| {
            let mut st = c.prepare("SELECT op, payload, base, base_version FROM outbox ORDER BY created_at")?;
            let rows = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap()
    }

    #[test]
    fn insert_and_update_queue_coalesced_ops() {
        let db = Db::open_in_memory().unwrap();
        db.tx(|tx| {
            insert(tx, "dsa_problems", "p1", fields! {"title" => "Two Sum", "pattern" => "Hashing", "difficulty" => "easy"})
        })
        .unwrap();
        db.tx(|tx| update(tx, "dsa_problems", "p1", fields! {"title" => "Two Sum II"})).unwrap();
        db.tx(|tx| update(tx, "dsa_problems", "p1", fields! {"notes" => "sorted input"})).unwrap();
        let ops = outbox(&db);
        assert_eq!(ops.len(), 1, "pending ops for one row coalesce");
        let payload: Fields = serde_json::from_str(&ops[0].1).unwrap();
        assert_eq!(payload["title"], "Two Sum II");
        assert_eq!(payload["notes"], "sorted input");
    }

    #[test]
    fn unchanged_update_is_a_no_op() {
        let db = Db::open_in_memory().unwrap();
        let id = db.read(|c| Ok(c.query_row("SELECT id FROM learning_items LIMIT 1", [], |r| r.get::<_, String>(0))?)).unwrap();
        let changed = db.tx(|tx| update(tx, "learning_items", &id, fields! {"stage" => 0})).unwrap();
        assert!(!changed);
        assert!(outbox(&db).is_empty(), "seed rows are not queued and no-op edits queue nothing");
        let changed = db.tx(|tx| update(tx, "learning_items", &id, fields! {"stage" => 2})).unwrap();
        assert!(changed);
        let ops = outbox(&db);
        let base: Fields = serde_json::from_str(&ops[0].2).unwrap();
        assert_eq!(base["stage"], 0, "base keeps the pre-edit value for 3-way merge");
    }

    #[test]
    fn rejects_unknown_fields() {
        let db = Db::open_in_memory().unwrap();
        let r = db.tx(|tx| insert(tx, "tasks", "t", fields! {"mastery" => 1}));
        assert!(r.is_err());
    }
}
