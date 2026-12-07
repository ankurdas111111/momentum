//! Export / import. Export writes every synced table + preferences as JSON. Import replaces local
//! data in one transaction after taking a raw SQLite snapshot, and unlinks cloud sync so a
//! restored backup is never silently overwritten (or pushed) without the user signing in again.

use std::path::Path;

use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

use crate::db::{kv_delete, schema_version, KvTable};
use crate::error::{invalid, AppError, AppResult};
use crate::store::sql_to_json;
use crate::sync::entities::ENTITIES;
use crate::util::now_ts;

const FORMAT: &str = "momentum-backup";

fn columns(conn: &Connection, table: &str) -> AppResult<Vec<String>> {
    let mut st = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let cols = st.query_map([], |r| r.get::<_, String>(1))?.collect::<Result<_, _>>()?;
    Ok(cols)
}

/// Local-only tables that are user data too (the uploaded plan and its ticks; review 2026-12-08).
const LOCAL_TABLES: &[&str] = &["plan_steps"];

fn table_names() -> impl Iterator<Item = &'static str> {
    ENTITIES.iter().map(|e| e.name).chain(LOCAL_TABLES.iter().copied())
}

pub fn export_value(conn: &Connection) -> AppResult<(Value, i32)> {
    let mut tables = Map::new();
    let mut rows_total = 0;
    for name in table_names() {
        let cols = columns(conn, name)?;
        let mut st = conn.prepare(&format!("SELECT {} FROM {}", cols.join(", "), name))?;
        let rows: Vec<Value> = st
            .query_map([], |r| {
                let mut m = Map::new();
                for (i, c) in cols.iter().enumerate() {
                    m.insert(c.clone(), sql_to_json(r.get_ref(i)?));
                }
                Ok(Value::Object(m))
            })?
            .collect::<Result<_, _>>()?;
        rows_total += rows.len() as i32;
        tables.insert(name.to_string(), Value::Array(rows));
    }
    let mut prefs = Map::new();
    let mut st = conn.prepare("SELECT key, value FROM preferences WHERE key != 'sync'")?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (k, v) = row?;
        prefs.insert(k, serde_json::from_str(&v).unwrap_or(Value::Null));
    }
    Ok((
        json!({
            "format": FORMAT,
            "formatVersion": 1,
            "schemaVersion": schema_version(conn)?,
            "exportedAt": now_ts(),
            "tables": tables,
            "preferences": prefs,
        }),
        rows_total,
    ))
}

pub fn export_to(conn: &Connection, path: &Path) -> AppResult<i32> {
    let (v, rows) = export_value(conn)?;
    std::fs::write(path, serde_json::to_vec_pretty(&v)?)?;
    Ok(rows)
}

/// Raw copy of the database (consistent snapshot, works while the app is running).
pub fn snapshot(conn: &Connection, path: &Path) -> AppResult<()> {
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    conn.execute("VACUUM INTO ?1", params![path.to_string_lossy()])?;
    Ok(())
}

pub fn import_value(conn: &mut Connection, v: &Value) -> AppResult<i32> {
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return invalid("This file is not a Momentum backup.");
    }
    let file_schema = v.get("schemaVersion").and_then(Value::as_i64).unwrap_or(0) as i32;
    if file_schema > schema_version(conn)? {
        return invalid("This backup comes from a newer version of Momentum. Update the app first.");
    }
    let tables = v.get("tables").and_then(Value::as_object).ok_or_else(|| AppError::Validation("Backup has no tables".into()))?;
    // Check before deleting anything: a backup missing a synced table would otherwise wipe it (review 2026-12-08).
    if let Some(missing) = ENTITIES.iter().find(|e| !tables.get(e.name).is_some_and(Value::is_array)) {
        return invalid(format!("This backup is incomplete: it has no {} table. Nothing was changed.", missing.name));
    }
    let tx = conn.transaction()?;
    let mut restored = 0;
    for name in table_names() {
        // Older backups have no local tables: keep what is on this device then.
        let Some(rows) = tables.get(name).and_then(Value::as_array) else { continue };
        let cols = columns(&tx, name)?;
        tx.execute(&format!("DELETE FROM {}", name), [])?;
        for row in rows {
            let obj = row.as_object().ok_or_else(|| AppError::Validation(format!("Bad row in {}", name)))?;
            let present: Vec<&String> = cols.iter().filter(|c| obj.contains_key(c.as_str())).collect();
            if !present.iter().any(|c| c.as_str() == "id") {
                return invalid(format!("A row in {} has no id", name));
            }
            let sql = format!(
                "INSERT INTO {} ({}) VALUES ({})",
                name,
                present.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", "),
                (1..=present.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ")
            );
            let values: Vec<rusqlite::types::Value> =
                present.iter().map(|c| crate::store::json_to_sql(&obj[c.as_str()])).collect();
            tx.execute(&sql, rusqlite::params_from_iter(values))?;
            restored += 1;
        }
    }
    if let Some(prefs) = v.get("preferences").and_then(Value::as_object) {
        for (k, val) in prefs {
            if k != "sync" && !val.is_null() {
                tx.execute(
                    "INSERT INTO preferences (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, val.to_string()],
                )?;
            }
        }
    }
    // Restored preferences must load and validate, or the Settings page breaks (review 2026-12-08).
    let restored_prefs = crate::services::prefs::load(&tx).map_err(|_| AppError::Validation("The backup's settings are not valid. Nothing was changed.".into()))?;
    crate::services::prefs::validate(&restored_prefs).map_err(|_| AppError::Validation("The backup's settings are not valid. Nothing was changed.".into()))?;
    // Local tables restored; the device must re-link before anything syncs again.
    tx.execute("DELETE FROM outbox", [])?;
    tx.execute("DELETE FROM sync_conflicts", [])?;
    tx.execute("UPDATE daily_plans SET generated = 1", [])?;
    for key in ["linked_user_id", "last_server_seq", "last_sync_at", "sync_email"] {
        kv_delete(&tx, KvTable::Meta, key)?;
    }
    // Derived DSA columns are not in the backup's guarantees: recompute.
    let ids: Vec<String> = {
        let mut st = tx.prepare("SELECT id FROM dsa_problems")?;
        let ids = st.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        ids
    };
    for id in ids {
        crate::services::dsa::recompute(&tx, &id)?;
    }
    tx.commit()?;
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::fields;
    use crate::store;

    #[test]
    fn an_incomplete_backup_changes_nothing_and_the_plan_is_backed_up() {
        let db = Db::open_in_memory().unwrap();
        db.tx(|tx| store::insert(tx, "dsa_problems", "p1", fields! {"title" => "Two Sum", "pattern" => "Hashing", "difficulty" => "easy"})).unwrap();
        let bad = json!({"format": FORMAT, "schemaVersion": 1, "tables": {}});
        assert!({ let mut c = db.lock(); import_value(&mut c, &bad).is_err() });
        let n: i64 = db.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM dsa_problems WHERE deleted_at IS NULL", [], |r| r.get(0))?)).unwrap();
        assert_eq!(n, 1, "nothing deleted");

        let day = crate::util::parse_date("2026-12-08").unwrap();
        db.tx(|tx| crate::services::plan_steps::import(tx, "track,step,title\njava,1,Generics\n", day).map(|_| ())).unwrap();
        let (v, _) = db.read(export_value).unwrap();
        let other = Db::open_in_memory().unwrap();
        { let mut c = other.lock(); import_value(&mut c, &v).unwrap(); }
        let steps: i64 = other.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM plan_steps", [], |r| r.get(0))?)).unwrap();
        assert_eq!(steps, 1, "uploaded plan survives a restore");
    }

    #[test]
    fn export_import_round_trip() {
        let db = Db::open_in_memory().unwrap();
        db.tx(|tx| store::insert(tx, "dsa_problems", "p1", fields! {"title" => "Two Sum", "pattern" => "Hashing", "difficulty" => "easy"})).unwrap();
        let (v, rows) = db.read(export_value).unwrap();
        assert!(rows > 60);
        let other = Db::open_in_memory().unwrap();
        let restored = { let mut c = other.lock(); import_value(&mut c, &v).unwrap() };
        assert_eq!(restored, rows);
        let n: i64 = other.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM dsa_problems", [], |r| r.get(0))?)).unwrap();
        assert_eq!(n, 1);
        let outbox: i64 = other.read(|c| Ok(c.query_row("SELECT COUNT(*) FROM outbox", [], |r| r.get(0))?)).unwrap();
        assert_eq!(outbox, 0);
    }

    #[test]
    fn rejects_foreign_files() {
        let db = Db::open_in_memory().unwrap();
        let mut c = db.lock();
        assert!(import_value(&mut c, &json!({"format": "other"})).is_err());
    }
}
