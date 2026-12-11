pub mod commands;
pub mod db;
mod dev_fixtures;
pub mod error;
pub mod models;
pub mod notifications;
pub mod platform;
pub mod services;
pub mod state;
pub mod store;
pub mod sync;
pub mod util;

use std::path::Path;
use std::sync::{Arc, Mutex};

use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use crate::db::Db;
use crate::platform::tray::TrayState;
use crate::state::{AppState, SYNC_EVENT};
use crate::sync::secrets::KeyringStore;
use crate::sync::service::{StatusListener, SyncService};

fn init_logging(dir: &Path) {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_env("MOMENTUM_LOG").unwrap_or_else(|_| EnvFilter::new("momentum_lib=info,warn"));
    let file = std::fs::create_dir_all(dir.join("logs"))
        .and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open(dir.join("logs").join("momentum.log")));
    let builder = tracing_subscriber::fmt().with_env_filter(filter).with_target(false);
    let _ = match file {
        Ok(f) => builder.with_ansi(false).with_writer(Mutex::new(f)).try_init(),
        Err(_) => builder.try_init(),
    };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Must be first: a second launch (or a deep link on Windows) focuses the running app.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| platform::show_main_window(app)))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .manage(TrayState::default())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            init_logging(&data_dir);
            let db = Arc::new(Db::open(&data_dir.join("momentum.sqlite3"))?);
            let device_id = db.read(services::prefs::device_id)?;
            // Load when the study day ends before anything asks for "today".
            let _ = db.read(services::prefs::day_end);
            tracing::info!(version = env!("CARGO_PKG_VERSION"), dir = %data_dir.display(), "Momentum starting");

            let handle = app.handle().clone();
            let listener: StatusListener = Box::new(move |status, data_changed| {
                let _ = handle.emit(SYNC_EVENT, status);
                if data_changed {
                    state::changed(&handle, true);
                }
            });
            let secrets = KeyringStore::new("dev.momentum.desktop", "supabase-session");
            let sync = Arc::new(SyncService::new(db.clone(), Box::new(secrets), device_id.clone(), listener));
            app.manage(AppState {
                db,
                device_id,
                data_dir,
                sync: sync.clone(),
                started_at: chrono::Local::now().naive_local(),
            });
            tauri::async_runtime::spawn(sync.run());
            tauri::async_runtime::spawn(notifications::run(app.handle().clone()));
            if let Err(e) = platform::tray::setup(app.handle()) {
                tracing::warn!("tray unavailable, continuing without it: {e}");
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let to_tray = app
                    .try_state::<AppState>()
                    .and_then(|s| s.db.read(services::prefs::close_to_tray).ok())
                    .unwrap_or(true);
                if to_tray && platform::tray::available(app) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::plan::get_today,
            commands::plan::set_day_mode,
            commands::plan::get_plan_mode,
            commands::plan::get_study_setup,
            commands::plan::save_study_setup,
            commands::plan::request_attention,
            commands::plan::get_my_plan,
            commands::plan::preview_plan_csv,
            commands::plan::import_plan_csv,
            commands::plan::clear_plan_track,
            commands::plan::set_plan_step_status,
            commands::plan::reset_plan_progress,
            commands::plan::save_plan_sample,
            commands::plan::get_progress,
            commands::plan::set_target_date,
            commands::plan::set_day_level,
            commands::plan::add_bonus_session,
            commands::plan::start_track,
            commands::plan::create_task,
            commands::plan::update_task,
            commands::plan::complete_task,
            commands::plan::reopen_task,
            commands::plan::skip_task,
            commands::plan::move_task,
            commands::plan::delete_task,
            commands::plan::reorder_tasks,
            commands::plan::list_carryover,
            commands::plan::list_backlog,
            commands::plan::list_day_tasks,
            commands::plan::start_focus,
            commands::plan::pause_focus,
            commands::plan::resume_focus,
            commands::plan::stop_focus,
            commands::plan::abandon_focus,
            commands::learning::get_roadmap,
            commands::learning::list_items,
            commands::learning::get_item,
            commands::learning::get_ladders,
            commands::learning::update_item,
            commands::learning::review_item,
            commands::learning::create_item,
            commands::learning::delete_item,
            commands::learning::get_dsa,
            commands::learning::create_problem,
            commands::learning::update_problem,
            commands::learning::delete_problem,
            commands::learning::list_attempts,
            commands::learning::log_attempt,
            commands::insights::get_analytics,
            commands::insights::get_week_review,
            commands::insights::save_week_notes,
            commands::insights::get_readiness,
            commands::insights::rate_readiness,
            commands::insights::list_achievements,
            commands::settings::get_preferences,
            commands::settings::save_preferences,
            commands::settings::list_blocks,
            commands::settings::save_block,
            commands::settings::delete_block,
            commands::settings::reorder_blocks,
            commands::settings::get_app_info,
            commands::settings::set_launch_at_login,
            commands::settings::send_test_notification,
            commands::settings::snooze_reminders,
            commands::settings::export_backup,
            commands::settings::snapshot_database,
            commands::settings::import_backup,
            commands::settings::sync_status,
            commands::settings::sync_sign_in,
            commands::settings::sync_sign_out,
            commands::settings::sync_now,
            commands::settings::list_conflicts,
            commands::settings::resolve_conflict,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Momentum");

    app.run(|app, event| {
        // macOS: clicking the Dock icon brings the hidden window back.
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = &event {
            platform::show_main_window(app);
        }
        let _ = (app, event);
    });
}
