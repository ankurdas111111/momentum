use std::path::PathBuf;
use std::sync::Arc;

use chrono::NaiveDateTime;
use rusqlite::Transaction;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::Db;
use crate::error::AppResult;
use crate::sync::service::SyncService;

pub struct AppState {
    pub db: Arc<Db>,
    pub device_id: String,
    pub data_dir: PathBuf,
    pub sync: Arc<SyncService>,
    pub started_at: NaiveDateTime,
}

pub const CHANGED_EVENT: &str = "momentum://changed";
pub const SYNC_EVENT: &str = "momentum://sync";

/// After any local write: refresh the tray, schedule a sync and (for writes that did not come
/// from the webview itself) tell the UI to reload.
pub fn changed(app: &AppHandle, notify_ui: bool) {
    crate::platform::tray::refresh(app);
    if let Some(s) = app.try_state::<AppState>() {
        s.sync.kick();
    }
    if notify_ui {
        let _ = app.emit(CHANGED_EVENT, ());
    }
}

/// Runs a write transaction for a command and performs the post-change hooks.
pub fn mutate<T>(app: &AppHandle, f: impl FnOnce(&Transaction) -> AppResult<T>) -> AppResult<T> {
    let state = app.state::<AppState>();
    let out = state.db.tx(f)?;
    changed(app, false);
    Ok(out)
}
