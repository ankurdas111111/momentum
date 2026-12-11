//! Focus sessions. Time is stored as accumulated seconds + the instant the session was last
//! resumed, so a running timer survives restarts. A session finishing never completes its task;
//! only an explicit "complete" does.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::error::{invalid, AppError, AppResult};
use crate::fields;
use crate::models::{ActiveSession, SessionState};
use crate::store;
use crate::util::{date_str, new_id, parse_ts, ts};

/// A forgotten timer must not turn into fake hours.
pub const MAX_SESSION_SECONDS: i64 = 4 * 3600;

#[derive(Debug, Clone)]
pub struct SessionRow {
    pub id: String,
    pub task_id: Option<String>,
    pub state: SessionState,
    pub planned_minutes: i32,
    pub accumulated_seconds: i64,
    pub resumed_at: Option<String>,
    pub started_at: String,
}

impl SessionRow {
    pub fn elapsed(&self, now: DateTime<Utc>) -> i64 {
        let running = match (self.state, self.resumed_at.as_deref().and_then(parse_ts)) {
            (SessionState::Running, Some(t)) => (now - t).num_seconds().max(0),
            _ => 0,
        };
        (self.accumulated_seconds + running).min(MAX_SESSION_SECONDS)
    }
}

pub fn active(conn: &Connection, device_id: &str) -> AppResult<Option<SessionRow>> {
    let row = conn
        .query_row(
            "SELECT id, task_id, state, planned_minutes, accumulated_seconds, resumed_at, started_at
             FROM study_sessions
             WHERE device_id = ?1 AND state IN ('running','paused') AND deleted_at IS NULL
             ORDER BY started_at DESC LIMIT 1",
            [device_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i32>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, String>(6)?,
                ))
            },
        )
        .optional()?;
    row.map(|(id, task_id, state, planned_minutes, accumulated_seconds, resumed_at, started_at)| {
        Ok(SessionRow {
            id,
            task_id,
            state: SessionState::parse(&state)?,
            planned_minutes,
            accumulated_seconds,
            resumed_at,
            started_at,
        })
    })
    .transpose()
}

pub fn active_view(conn: &Connection, device_id: &str, now: DateTime<Utc>) -> AppResult<Option<ActiveSession>> {
    let Some(s) = active(conn, device_id)? else { return Ok(None) };
    let title: String = match &s.task_id {
        Some(t) => conn
            .query_row("SELECT title FROM tasks WHERE id = ?1", [t], |r| r.get(0))
            .optional()?
            .unwrap_or_else(|| "Focus session".into()),
        None => "Focus session".into(),
    };
    Ok(Some(ActiveSession {
        elapsed_seconds: s.elapsed(now) as i32,
        id: s.id,
        task_id: s.task_id,
        task_title: title,
        state: s.state,
        planned_minutes: s.planned_minutes,
        started_at: s.started_at,
    }))
}

pub fn start(tx: &Transaction, device_id: &str, task_id: &str, day: NaiveDate, now: DateTime<Utc>) -> AppResult<String> {
    if active(tx, device_id)?.is_some() {
        return Err(AppError::Conflict("A focus session is already running. Finish or stop it first.".into()));
    }
    let (status, estimated): (String, i32) = tx
        .query_row(
            "SELECT status, estimated_minutes FROM tasks WHERE id = ?1 AND deleted_at IS NULL",
            [task_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::NotFound("task".into()))?;
    if status == "done" {
        return invalid("This task is already complete. Reopen it to keep working on it.");
    }
    let id = new_id();
    let t = ts(now);
    store::insert(tx, "study_sessions", &id, fields! {
        "task_id" => task_id, "device_id" => device_id, "session_date" => date_str(day),
        "state" => "running", "planned_minutes" => estimated, "accumulated_seconds" => 0,
        "resumed_at" => t, "started_at" => t, "ended_at" => serde_json::Value::Null
    })?;
    Ok(id)
}

fn require_active(tx: &Transaction, device_id: &str) -> AppResult<SessionRow> {
    active(tx, device_id)?.ok_or_else(|| AppError::NotFound("active focus session".into()))
}

pub fn pause(tx: &Transaction, device_id: &str, now: DateTime<Utc>) -> AppResult<()> {
    let s = require_active(tx, device_id)?;
    if s.state != SessionState::Running {
        return Ok(());
    }
    store::update(tx, "study_sessions", &s.id, fields! {
        "state" => "paused", "accumulated_seconds" => s.elapsed(now), "resumed_at" => serde_json::Value::Null
    })?;
    Ok(())
}

pub fn resume(tx: &Transaction, device_id: &str, now: DateTime<Utc>) -> AppResult<()> {
    let s = require_active(tx, device_id)?;
    if s.state != SessionState::Paused {
        return Ok(());
    }
    store::update(tx, "study_sessions", &s.id, fields! {"state" => "running", "resumed_at" => ts(now)})?;
    Ok(())
}

/// Ends the active session in `state` (completed / stopped / abandoned). Returns it.
pub fn finish(tx: &Transaction, device_id: &str, state: SessionState, now: DateTime<Utc>) -> AppResult<SessionRow> {
    let s = require_active(tx, device_id)?;
    let secs = s.elapsed(now);
    store::update(tx, "study_sessions", &s.id, fields! {
        "state" => state.as_str(), "accumulated_seconds" => secs,
        "resumed_at" => serde_json::Value::Null, "ended_at" => ts(now)
    })?;
    Ok(SessionRow { state, accumulated_seconds: secs, resumed_at: None, ..s })
}

/// Studied minutes per day: finished sessions (completed/stopped; abandoned time is discarded)
/// plus minutes entered by hand on completed tasks.
pub fn minutes_by_date(conn: &Connection, from: NaiveDate, to: NaiveDate) -> AppResult<HashMap<String, i32>> {
    let mut out: HashMap<String, i32> = HashMap::new();
    let mut st = conn.prepare(
        "SELECT session_date, SUM(accumulated_seconds) FROM study_sessions
         WHERE deleted_at IS NULL AND state IN ('completed','stopped') AND session_date BETWEEN ?1 AND ?2
         GROUP BY session_date",
    )?;
    for row in st.query_map(params![date_str(from), date_str(to)], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
        let (d, secs) = row?;
        *out.entry(d).or_default() += ((secs + 30) / 60) as i32;
    }
    let mut st = conn.prepare(
        "SELECT plan_date, SUM(manual_minutes) FROM tasks
         WHERE deleted_at IS NULL AND status = 'done' AND plan_date BETWEEN ?1 AND ?2 GROUP BY plan_date",
    )?;
    for row in st.query_map(params![date_str(from), date_str(to)], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?)))? {
        let (d, m) = row?;
        *out.entry(d).or_default() += m;
    }
    Ok(out)
}

/// Like `minutes_by_date`, without time on the daily job-applications task: study pace only.
pub fn study_minutes_by_date(conn: &Connection, from: NaiveDate, to: NaiveDate) -> AppResult<HashMap<String, i32>> {
    let mut out = minutes_by_date(conn, from, to)?;
    let title = crate::services::planner::JOB_APPLICATIONS_TITLE;
    let mut st = conn.prepare(
        "SELECT s.session_date, SUM(s.accumulated_seconds) FROM study_sessions s JOIN tasks t ON t.id = s.task_id
         WHERE s.deleted_at IS NULL AND s.state IN ('completed','stopped') AND s.session_date BETWEEN ?1 AND ?2
           AND t.category = 'other' AND t.title = ?3
         GROUP BY s.session_date",
    )?;
    for row in st.query_map(params![date_str(from), date_str(to), title], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
        let (d, secs) = row?;
        *out.entry(d).or_default() -= ((secs + 30) / 60) as i32;
    }
    let mut st = conn.prepare(
        "SELECT plan_date, SUM(manual_minutes) FROM tasks
         WHERE deleted_at IS NULL AND status = 'done' AND plan_date BETWEEN ?1 AND ?2 AND category = 'other' AND title = ?3
         GROUP BY plan_date",
    )?;
    for row in st.query_map(params![date_str(from), date_str(to), title], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?)))? {
        let (d, m) = row?;
        *out.entry(d).or_default() -= m;
    }
    for v in out.values_mut() {
        *v = (*v).max(0);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::util::parse_date;
    use chrono::Duration;

    fn task(db: &Db) -> String {
        db.tx(|tx| {
            store::insert(tx, "tasks", "t1", fields! {"title" => "Generics", "category" => "java", "estimated_minutes" => 20})?;
            Ok("t1".to_string())
        })
        .unwrap()
    }

    #[test]
    fn pause_resume_accumulates_and_abandon_discards() {
        let db = Db::open_in_memory().unwrap();
        let t = task(&db);
        let day = parse_date("2026-12-05").unwrap();
        let t0 = Utc::now();
        db.tx(|tx| start(tx, "dev", &t, day, t0)).unwrap();
        assert!(db.tx(|tx| start(tx, "dev", &t, day, t0)).is_err(), "one active session per device");
        db.tx(|tx| pause(tx, "dev", t0 + Duration::minutes(10))).unwrap();
        db.tx(|tx| resume(tx, "dev", t0 + Duration::minutes(30))).unwrap();
        let s = db.tx(|tx| finish(tx, "dev", SessionState::Stopped, t0 + Duration::minutes(35))).unwrap();
        assert_eq!(s.accumulated_seconds, 15 * 60, "paused time is not counted");
        db.tx(|tx| start(tx, "dev", &t, day, t0)).unwrap();
        db.tx(|tx| finish(tx, "dev", SessionState::Abandoned, t0 + Duration::minutes(50))).unwrap();
        let m = db.read(|c| minutes_by_date(c, day, day)).unwrap();
        assert_eq!(m.get("2026-12-05"), Some(&15));
    }

    #[test]
    fn forgotten_timer_is_capped() {
        let s = SessionRow {
            id: "s".into(),
            task_id: None,
            state: SessionState::Running,
            planned_minutes: 20,
            accumulated_seconds: 0,
            resumed_at: Some(ts(Utc::now() - Duration::hours(12))),
            started_at: ts(Utc::now()),
        };
        assert_eq!(s.elapsed(Utc::now()), MAX_SESSION_SECONDS);
    }
}
