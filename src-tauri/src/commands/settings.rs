use std::path::PathBuf;

use chrono::{Duration, Utc};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::db::{kv_delete, kv_set, schema_version, KvTable};
use crate::error::{invalid, AppError, AppResult};
use crate::models::*;
use crate::notifications;
use crate::services::{backup, prefs};
use crate::state::{changed, mutate, AppState};
use crate::sync::conflicts;
use crate::util::ts;

#[tauri::command]
pub async fn get_preferences(state: State<'_, AppState>) -> AppResult<Preferences> {
    state.db.read(prefs::load)
}

#[tauri::command]
pub async fn save_preferences(app: AppHandle, state: State<'_, AppState>, preferences: Preferences) -> AppResult<Preferences> {
    // One transaction for all keys, and today re-fitted to new day lengths (review 2026-12-08).
    state.db.tx(|tx| {
        prefs::save(tx, &preferences)?;
        let day = crate::util::today();
        if let Some(plan) = crate::services::planner::get_plan(tx, day)? {
            let level = if crate::services::day_level::is_high(tx, day)? {
                "high"
            } else {
                match plan.mode {
                    StudyMode::Full => "normal",
                    StudyMode::Reduced => "low",
                    StudyMode::Minimum => "minimum",
                }
            };
            crate::services::day_level::set(tx, day, level, day)?;
        }
        Ok(())
    })?;
    changed(&app, false);
    state.db.read(prefs::load)
}

#[tauri::command]
pub async fn list_blocks(state: State<'_, AppState>) -> AppResult<Vec<ScheduleBlock>> {
    state.db.read(prefs::blocks)
}

#[tauri::command]
pub async fn save_block(app: AppHandle, input: ScheduleBlockInput) -> AppResult<Vec<ScheduleBlock>> {
    mutate(&app, |tx| {
        prefs::save_block(tx, &input)?;
        prefs::blocks(tx)
    })
}

#[tauri::command]
pub async fn delete_block(app: AppHandle, id: String) -> AppResult<Vec<ScheduleBlock>> {
    mutate(&app, |tx| {
        prefs::delete_block(tx, &id)?;
        prefs::blocks(tx)
    })
}

#[tauri::command]
pub async fn reorder_blocks(app: AppHandle, ids: Vec<String>) -> AppResult<Vec<ScheduleBlock>> {
    mutate(&app, |tx| {
        prefs::reorder_blocks(tx, &ids)?;
        prefs::blocks(tx)
    })
}

#[tauri::command]
pub async fn get_app_info(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppInfo> {
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        platform: crate::platform::platform_name().into(),
        data_dir: state.data_dir.to_string_lossy().into_owned(),
        schema_version: state.db.read(schema_version)?,
        launch_at_login: app.autolaunch().is_enabled().unwrap_or(false),
        notification_permission: notifications::permission(&app),
        snoozed_until: state.db.read(notifications::snoozed_until)?.map(ts),
        tray_available: crate::platform::tray::available(&app),
    })
}

#[tauri::command]
pub async fn set_launch_at_login(app: AppHandle, enabled: bool) -> AppResult<bool> {
    let m = app.autolaunch();
    let r = if enabled { m.enable() } else { m.disable() };
    r.map_err(|e| AppError::Platform(format!("launch at login: {e}")))?;
    m.is_enabled().map_err(|e| AppError::Platform(e.to_string()))
}

#[tauri::command]
pub async fn send_test_notification(app: AppHandle) -> AppResult<String> {
    if notifications::permission(&app) == "prompt" {
        use tauri_plugin_notification::NotificationExt;
        let _ = app.notification().request_permission();
    }
    notifications::show(&app, "Momentum reminders are on", "This is how a study reminder will look.")?;
    Ok(notifications::permission(&app))
}

#[tauri::command]
pub async fn snooze_reminders(app: AppHandle, state: State<'_, AppState>, minutes: i32) -> AppResult<()> {
    if !(0..=24 * 60).contains(&minutes) {
        return invalid("Snooze is 0 to 1440 minutes.");
    }
    state.db.read(|c| {
        if minutes == 0 {
            kv_delete(c, KvTable::Meta, "snooze_until")
        } else {
            kv_set(c, KvTable::Meta, "snooze_until", &ts(Utc::now() + Duration::minutes(minutes as i64)))
        }
    })?;
    changed(&app, false);
    Ok(())
}

fn checked_path(path: &str, ext: &str) -> AppResult<PathBuf> {
    let p = PathBuf::from(path);
    if !p.is_absolute() {
        return invalid("Choose a location with the file dialog.");
    }
    // Only the file type this command writes or reads (review 2026-12-08: snapshot replaced any existing file).
    if !p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
        return invalid(format!("Choose a .{ext} file."));
    }
    Ok(p)
}

#[tauri::command]
pub async fn export_backup(state: State<'_, AppState>, path: String) -> AppResult<ExportResult> {
    let p = checked_path(&path, "json")?;
    let rows = state.db.read(|c| backup::export_to(c, &p))?;
    Ok(ExportResult { path, rows })
}

#[tauri::command]
pub async fn snapshot_database(state: State<'_, AppState>, path: String) -> AppResult<ExportResult> {
    let p = checked_path(&path, "sqlite3")?;
    state.db.read(|c| backup::snapshot(c, &p))?;
    Ok(ExportResult { path, rows: 0 })
}

#[tauri::command]
pub async fn import_backup(app: AppHandle, state: State<'_, AppState>, path: String) -> AppResult<i32> {
    let p = checked_path(&path, "json")?;
    let raw = std::fs::read(&p)?;
    let value: serde_json::Value = serde_json::from_slice(&raw).map_err(|_| AppError::Validation("This file is not a Momentum backup.".into()))?;
    let safety = state.data_dir.join("backups").join(format!("before-restore-{}.sqlite3", Utc::now().format("%Y%m%d-%H%M%S")));
    std::fs::create_dir_all(safety.parent().unwrap_or(&state.data_dir))?;
    state.db.read(|c| backup::snapshot(c, &safety))?;
    // No sync pass may write into the database while it is being replaced (review 2026-12-08).
    let restored = {
        let _no_sync = state.sync.exclusive().await;
        let mut conn = state.db.lock();
        backup::import_value(&mut conn, &value)?
    };
    let _ = state.sync.sign_out().await;
    changed(&app, true);
    Ok(restored)
}

// ---------- sync ----------

#[tauri::command]
pub async fn sync_status(state: State<'_, AppState>) -> AppResult<SyncStatus> {
    Ok(state.sync.status())
}

#[tauri::command]
pub async fn sync_sign_in(app: AppHandle, credentials: Credentials, create_account: bool) -> AppResult<SyncStatus> {
    let sync = app.state::<AppState>().sync.clone();
    sync.sign_in(&credentials.email, &credentials.password, create_account).await
}

#[tauri::command]
pub async fn sync_sign_out(app: AppHandle) -> AppResult<SyncStatus> {
    let sync = app.state::<AppState>().sync.clone();
    sync.sign_out().await
}

#[tauri::command]
pub async fn sync_now(app: AppHandle) -> AppResult<SyncStatus> {
    let sync = app.state::<AppState>().sync.clone();
    sync.sync_now().await?;
    Ok(sync.status())
}

#[tauri::command]
pub async fn list_conflicts(state: State<'_, AppState>) -> AppResult<Vec<SyncConflict>> {
    state.db.read(conflicts::list)
}

#[tauri::command]
pub async fn resolve_conflict(app: AppHandle, id: String, keep_local: bool) -> AppResult<()> {
    mutate(&app, |tx| conflicts::resolve(tx, &id, keep_local))
}
