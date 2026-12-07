//! Achievements are earned only from recorded evidence (independent work, explanations, milestones,
//! coming back after a break). Ids are deterministic, so each one is earned once across devices.

use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::error::AppResult;
use crate::fields;
use crate::models::Achievement;
use crate::store;
use crate::util::{date_str, parse_date, stable_id};

pub fn award(tx: &Transaction, key: &str, kind: &str, title: &str, detail: &str, on: NaiveDate) -> AppResult<bool> {
    let id = stable_id(&format!("achievement:{key}"));
    if store::exists(tx, "achievements", &id)? {
        return Ok(false);
    }
    store::insert(tx, "achievements", &id, fields! {
        "kind" => kind, "title" => title, "detail" => detail, "earned_on" => date_str(on)
    })?;
    Ok(true)
}

pub fn recent(conn: &Connection, since: NaiveDate) -> AppResult<Option<Achievement>> {
    Ok(conn
        .query_row(
            "SELECT id, kind, title, detail, earned_on FROM achievements
             WHERE deleted_at IS NULL AND earned_on >= ?1 ORDER BY earned_on DESC, created_at DESC LIMIT 1",
            [date_str(since)],
            |r| Ok(Achievement { id: r.get(0)?, kind: r.get(1)?, title: r.get(2)?, detail: r.get(3)?, earned_on: r.get(4)? }),
        )
        .optional()?)
}

pub fn list(conn: &Connection, limit: i32) -> AppResult<Vec<Achievement>> {
    let mut st = conn.prepare(
        "SELECT id, kind, title, detail, earned_on FROM achievements WHERE deleted_at IS NULL
         ORDER BY earned_on DESC, created_at DESC LIMIT ?1",
    )?;
    let rows = st.query_map([limit], |r| {
        Ok(Achievement { id: r.get(0)?, kind: r.get(1)?, title: r.get(2)?, detail: r.get(3)?, earned_on: r.get(4)? })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Days with any recorded study before `day` (sessions or manual minutes).
pub fn last_active_before(conn: &Connection, day: NaiveDate) -> AppResult<Option<NaiveDate>> {
    let d: Option<String> = conn.query_row(
        "SELECT MAX(d) FROM (
           SELECT session_date AS d FROM study_sessions
            WHERE deleted_at IS NULL AND state IN ('completed','stopped') AND accumulated_seconds >= 60 AND session_date < ?1
           UNION ALL
           SELECT plan_date AS d FROM tasks
            WHERE deleted_at IS NULL AND status = 'done' AND plan_date < ?1
         )",
        params![date_str(day)],
        |r| r.get(0),
    )?;
    Ok(d.as_deref().and_then(parse_date))
}

/// Recognise restarting after 2+ days away (never punish the gap itself).
pub fn check_recovery(tx: &Transaction, day: NaiveDate) -> AppResult<()> {
    if let Some(last) = last_active_before(tx, day)? {
        let gap = (day - last).num_days() - 1;
        if gap >= 2 {
            award(
                tx,
                &format!("recovery:{}", date_str(day)),
                "recovery",
                "Back on track",
                &format!("You studied again after {gap} days away. Restarting is the habit that matters."),
                day,
            )?;
        }
    }
    Ok(())
}
