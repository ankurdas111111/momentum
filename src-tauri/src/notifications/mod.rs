//! Reminder loop. Runs while the app process runs (window open or hidden to the tray/menu bar).
//! After the user quits, nothing runs: Momentum does not install a background daemon. "Launch at
//! login" (Settings) is the supported way to keep reminders across restarts.

pub mod rules;

use std::collections::HashSet;
use std::time::Duration;

use chrono::{DateTime, Local, NaiveDateTime, Utc};
use rusqlite::{params, Transaction};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::{NotificationExt, PermissionState};

use crate::db::{kv_get, KvTable};
use crate::error::{AppError, AppResult};
use crate::models::{Slot, TaskStatus};
use crate::services::{planner, prefs, sessions, tasks, today};
use crate::state::AppState;
use crate::util::{date_str, parse_ts};
use rules::{ActiveTimer, Context, NextTask, Reminder};

pub const TICK: Duration = Duration::from_secs(30);

fn local(t: DateTime<Utc>) -> NaiveDateTime {
    t.with_timezone(&Local).naive_local()
}

pub fn snoozed_until(conn: &rusqlite::Connection) -> AppResult<Option<DateTime<Utc>>> {
    Ok(kv_get(conn, KvTable::Meta, "snooze_until")?.as_deref().and_then(parse_ts).filter(|t| *t > Utc::now()))
}

pub fn build_context(tx: &Transaction, device_id: &str, now: DateTime<Local>, started: NaiveDateTime) -> AppResult<Context> {
    let day = crate::util::study_date(now);
    planner::ensure_today(tx, day)?; // daily reset: a new day gets its plan even if the window stays hidden
    let list = tasks::for_date(tx, day)?;
    let active = sessions::active(tx, device_id)?;
    let utc_now = now.with_timezone(&Utc);
    let slot = today::current_slot(tx, now)?;
    let as_next = |t: &crate::models::Task| NextTask {
        title: t.title.clone(),
        minutes: t.estimated_minutes,
        category: t.category.as_str().to_string(),
    };
    let next_id = today::next_task(&list, None, slot);
    let next_task = next_id.and_then(|id| list.iter().find(|t| t.id == id)).map(as_next);
    let next_workday_task = list
        .iter()
        .filter(|t| t.status == TaskStatus::Todo && t.slot == Slot::Workday)
        .min_by_key(|t| (t.priority, t.ord))
        .map(as_next);
    let mut completed = sessions::minutes_by_date(tx, day, day)?.get(&date_str(day)).copied().unwrap_or(0);
    let active_timer = active.as_ref().map(|a| {
        let elapsed = a.elapsed(utc_now);
        completed += (elapsed / 60) as i32;
        ActiveTimer {
            id: a.id.clone(),
            title: a.task_id.as_ref().and_then(|id| list.iter().find(|t| &t.id == id)).map(|t| t.title.clone()).unwrap_or_else(|| "Focus session".into()),
            state: a.state,
            elapsed_seconds: elapsed,
            planned_minutes: a.planned_minutes,
        }
    });
    let mut fired_today = HashSet::new();
    let mut last_workday_nudge = None;
    {
        let mut st = tx.prepare("SELECT key, fired_at FROM reminder_log WHERE fired_on = ?1")?;
        for row in st.query_map([date_str(day)], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (k, at) = row?;
            if k.starts_with("workday:") {
                let at = parse_ts(&at).map(local);
                last_workday_nudge = last_workday_nudge.max(at);
            }
            fired_today.insert(k);
        }
    }
    let last_activity: Option<String> = tx.query_row(
        "SELECT MAX(COALESCE(ended_at, resumed_at, started_at)) FROM study_sessions WHERE device_id = ?1 AND session_date = ?2",
        params![device_id, date_str(day)],
        |r| r.get(0),
    )?;
    Ok(Context {
        now: now.naive_local(),
        prefs: prefs::reminders(tx)?,
        snoozed_until: snoozed_until(tx)?.map(local),
        next_task,
        next_workday_task,
        remaining_minutes: tasks::remaining_minutes(tx, day)?,
        completed_minutes: completed,
        minimum_minutes: prefs::capacity(tx)?.minimum,
        active: active_timer,
        fired_today,
        last_workday_nudge,
        last_activity: last_activity.as_deref().and_then(parse_ts).map(local),
        app_started_at: started,
    })
}

pub fn permission(app: &AppHandle) -> String {
    match app.notification().permission_state() {
        Ok(PermissionState::Granted) => "granted",
        Ok(PermissionState::Denied) => "denied",
        Ok(_) => "prompt",
        Err(_) => "unknown",
    }
    .to_string()
}

pub fn show(app: &AppHandle, title: &str, body: &str) -> AppResult<()> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| AppError::Platform(format!("notification: {e}")))
}

/// Asks the OS to draw attention to the window: Dock bounce on macOS, taskbar flash on Windows.
pub fn attention(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let focused = w.is_focused().unwrap_or(false) && w.is_visible().unwrap_or(false);
        if !focused {
            let _ = w.request_user_attention(Some(tauri::UserAttentionType::Critical));
        }
    }
}

#[derive(Clone, serde::Serialize)]
struct InAppReminder<'a> {
    key: &'a str,
    title: &'a str,
    body: &'a str,
}

fn send(app: &AppHandle, state: &AppState, r: &Reminder, day: chrono::NaiveDate) -> AppResult<()> {
    // Logged first so a failing OS call can't turn into a retry storm.
    state.db.read(|c| {
        c.execute(
            "INSERT OR IGNORE INTO reminder_log (fired_on, key, fired_at) VALUES (?1, ?2, ?3)",
            params![date_str(day), r.key, crate::util::now_ts()],
        )?;
        Ok(())
    })?;
    // Shown inside the window too, so a reminder is never lost to OS notification settings.
    let _ = app.emit("momentum://reminder", InAppReminder { key: &r.key, title: &r.title, body: &r.body });
    if r.key.starts_with("timer:") {
        attention(app);
    }
    if permission(app) == "denied" {
        tracing::info!(key = %r.key, "notification permission denied; reminder skipped");
        return Ok(());
    }
    show(app, &r.title, &r.body)
}

fn tick(app: &AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    let now = Local::now();
    let ctx = state.db.tx(|tx| build_context(tx, &state.device_id, now, state.started_at))?;
    crate::platform::tray::refresh(app);
    if let Some(r) = rules::due(&ctx) {
        send(app, &state, &r, crate::util::study_date(now))?;
    }
    Ok(())
}

pub async fn run(app: AppHandle) {
    let mut interval = tokio::time::interval(TICK);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        if let Err(e) = tick(&app) {
            tracing::warn!("reminder tick failed: {e}");
        }
    }
}
