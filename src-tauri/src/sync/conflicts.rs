//! Listing and resolving recorded sync conflicts. Resolving with the local value writes it as a
//! normal edit, so it syncs like any other change.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::models::SyncConflict;
use crate::store::{self, Fields};
use crate::util::now_ts;

fn record_title(conn: &Connection, entity: &str, id: &str) -> String {
    let col = match entity {
        "daily_plans" => "plan_date",
        "weekly_reviews" => "week_start",
        "study_sessions" => "session_date",
        "dsa_attempts" => "attempted_on",
        "progress_events" => "occurred_on",
        _ => "title",
    };
    if crate::sync::entities::spec(entity).is_none() {
        return id.to_string();
    }
    conn.query_row(&format!("SELECT {col} FROM {entity} WHERE id = ?1"), [id], |r| r.get::<_, String>(0))
        .optional()
        .ok()
        .flatten()
        .unwrap_or_else(|| id.to_string())
}

pub fn list(conn: &Connection) -> AppResult<Vec<SyncConflict>> {
    let mut st = conn.prepare(
        "SELECT id, entity, entity_id, field, local_value, server_value, detected_at FROM sync_conflicts
         WHERE resolved_at IS NULL ORDER BY detected_at DESC LIMIT 200",
    )?;
    let rows: Vec<(String, String, String, String, String, String, String)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, entity, entity_id, field, local_value, server_value, detected_at)| SyncConflict {
            record_title: record_title(conn, &entity, &entity_id),
            id,
            entity,
            entity_id,
            field,
            local_value,
            server_value,
            detected_at,
        })
        .collect())
}

/// keep_local = true restores this device's value; false keeps the synced value.
pub fn resolve(tx: &Transaction, conflict_id: &str, keep_local: bool) -> AppResult<()> {
    let (entity, entity_id, field, local, server): (String, String, String, String, String) = tx
        .query_row(
            "SELECT entity, entity_id, field, local_value, server_value FROM sync_conflicts WHERE id = ?1 AND resolved_at IS NULL",
            [conflict_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("conflict".into()))?;
    if keep_local {
        let local: Value = serde_json::from_str(&local)?;
        let server: Value = serde_json::from_str(&server)?;
        if field == "*" {
            // Row-level: either restore a row deleted elsewhere with the local edit, or bring
            // back the server copy of a row deleted here.
            let fields: Fields = match (local, server) {
                (Value::String(s), Value::Object(srv)) if s == "deleted" => srv,
                (Value::Object(patch), _) => patch,
                _ => Fields::new(),
            };
            let allowed = crate::sync::entities::spec(&entity).map(|e| e.fields).unwrap_or(&[]);
            let fields: Fields = fields.into_iter().filter(|(k, _)| allowed.contains(&k.as_str())).collect();
            store::restore(tx, &entity, &entity_id, fields)?;
        } else {
            let mut f = Fields::new();
            f.insert(field, local);
            store::update(tx, &entity, &entity_id, f)?;
        }
    }
    tx.execute(
        "UPDATE sync_conflicts SET resolved_at = ?1, resolution = ?2 WHERE id = ?3",
        params![now_ts(), if keep_local { "kept_local" } else { "kept_server" }, conflict_id],
    )?;
    Ok(())
}
