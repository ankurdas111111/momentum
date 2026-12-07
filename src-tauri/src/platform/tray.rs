//! Menu bar (macOS) / system tray (Windows) companion. If the OS refuses a tray icon the app
//! keeps working without it; close-to-tray is then disabled so the window can't vanish.

use std::sync::Mutex;

use chrono::{Duration, Local, Utc};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::db::{kv_delete, kv_set, KvTable};
use crate::error::AppResult;
use crate::models::{SessionState, TaskStatus};
use crate::notifications::snoozed_until;
use crate::services::{sessions, today};
use crate::state::AppState;
use crate::util::ts;

pub struct TrayHandles {
    icon: TrayIcon<Wry>,
    status: MenuItem<Wry>,
    next: MenuItem<Wry>,
    focus: MenuItem<Wry>,
    stop: MenuItem<Wry>,
    complete: MenuItem<Wry>,
    snooze: MenuItem<Wry>,
}

#[derive(Default)]
pub struct TrayState(pub Mutex<Option<TrayHandles>>);

pub fn available(app: &AppHandle) -> bool {
    app.try_state::<TrayState>().is_some_and(|s| s.0.lock().map(|g| g.is_some()).unwrap_or(false))
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str, enabled: bool| MenuItem::with_id(app, id, text, enabled, None::<&str>);
    let status = item("status", "Today: loading…", false)?;
    let next = item("next", "Next: —", false)?;
    let focus = item("focus", "Start focus session", true)?;
    let stop = item("stop", "Stop and keep time", false)?;
    let complete = item("complete", "Complete current task…", false)?;
    let snooze = item("snooze", "Snooze reminders for 1 hour", true)?;
    let open = item("open", "Open Momentum", true)?;
    let quit = item("quit", "Quit Momentum", true)?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &next,
            &PredefinedMenuItem::separator(app)?,
            &focus,
            &stop,
            &complete,
            &snooze,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &quit,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id("momentum")
        .menu(&menu)
        .tooltip("Momentum")
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, event| {
            if let Err(e) = handle(app, event.id().as_ref()) {
                tracing::warn!("tray action failed: {e}");
                let _ = crate::notifications::show(app, "Momentum", &e.to_string());
            }
        })
        .on_tray_icon_event(|tray, event| {
            // Windows convention: left click opens the window, right click shows the menu.
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                if !cfg!(target_os = "macos") {
                    crate::platform::show_main_window(tray.app_handle());
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    let icon = builder.build(app)?;
    let handles = TrayHandles { icon, status, next, focus, stop, complete, snooze };
    *app.state::<TrayState>().0.lock().unwrap_or_else(|p| p.into_inner()) = Some(handles);
    refresh(app);
    Ok(())
}

fn handle(app: &AppHandle, id: &str) -> AppResult<()> {
    let state = app.state::<AppState>();
    let device = state.device_id.clone();
    let now = Utc::now();
    match id {
        "focus" => {
            state.db.tx(|tx| match sessions::active(tx, &device)? {
                Some(s) if s.state == SessionState::Running => sessions::pause(tx, &device, now),
                Some(_) => sessions::resume(tx, &device, now),
                None => {
                    let v = today::view(tx, &device, Local::now())?;
                    match v.next_task_id {
                        Some(task) => sessions::start(tx, &device, &task, Local::now().date_naive(), now).map(|_| ()),
                        None => Err(crate::error::AppError::Validation("Nothing left in today's plan.".into())),
                    }
                }
            })?;
        }
        "stop" => {
            state.db.tx(|tx| sessions::finish(tx, &device, SessionState::Stopped, now).map(|_| ()))?;
        }
        "complete" => {
            crate::platform::show_main_window(app);
            let _ = app.emit("momentum://complete-active", ());
            return Ok(());
        }
        "snooze" => {
            state.db.read(|c| match snoozed_until(c)? {
                Some(_) => kv_delete(c, KvTable::Meta, "snooze_until"),
                None => kv_set(c, KvTable::Meta, "snooze_until", &ts(now + Duration::hours(1))),
            })?;
        }
        "open" => {
            crate::platform::show_main_window(app);
            return Ok(());
        }
        "quit" => {
            app.exit(0);
            return Ok(());
        }
        _ => return Ok(()),
    }
    crate::state::changed(app, true);
    Ok(())
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

/// Re-reads today's state and updates the tray text. Cheap; called on every change and tick.
pub fn refresh(app: &AppHandle) {
    let Some(tray_state) = app.try_state::<TrayState>() else { return };
    let guard = tray_state.0.lock().unwrap_or_else(|p| p.into_inner());
    let Some(h) = guard.as_ref() else { return };
    let state = app.state::<AppState>();
    let view = state.db.tx(|tx| today::view(tx, &state.device_id, Local::now()));
    let snoozed = state.db.read(snoozed_until).ok().flatten();
    let Ok(v) = view else { return };
    let next = v.next_task_id.as_ref().and_then(|id| v.tasks.iter().find(|t| &t.id == id));
    let _ = h.status.set_text(format!("Today: {} of {} min", v.completed_minutes, v.capacity_minutes));
    let _ = h.next.set_text(match next {
        Some(t) => format!("Next: {}", clip(&t.title, 48)),
        None if v.tasks.iter().all(|t| t.status != TaskStatus::Todo) => "Today's plan is done".into(),
        None => "Next: —".into(),
    });
    let (focus_text, timer_title) = match &v.active_session {
        Some(a) if a.state == SessionState::Running => ("Pause focus session".to_string(), Some(format!("{}m", a.elapsed_seconds / 60))),
        Some(_) => ("Resume focus session".to_string(), Some("paused".to_string())),
        None => ("Start focus session".to_string(), None),
    };
    let _ = h.focus.set_text(focus_text);
    let _ = h.focus.set_enabled(v.active_session.is_some() || next.is_some());
    let _ = h.stop.set_enabled(v.active_session.is_some());
    let _ = h.complete.set_enabled(v.active_session.as_ref().is_some_and(|a| a.task_id.is_some()));
    let _ = h.snooze.set_text(match snoozed {
        Some(t) => format!("Resume reminders (snoozed until {})", t.with_timezone(&Local).format("%H:%M")),
        None => "Snooze reminders for 1 hour".into(),
    });
    let tooltip = match &timer_title {
        Some(t) => format!("Momentum · focus {t}"),
        None => format!("Momentum · {} of {} min today", v.completed_minutes, v.capacity_minutes),
    };
    let _ = h.icon.set_tooltip(Some(tooltip));
    // macOS shows a short title next to the menu bar icon; other platforms ignore it.
    #[cfg(target_os = "macos")]
    let _ = h.icon.set_title(timer_title.as_deref());
}
