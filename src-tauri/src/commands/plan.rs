use chrono::{Local, Utc};
use tauri::{AppHandle, State};

use crate::error::{AppError, AppResult};
use crate::models::*;
use crate::services::{planner, sessions, tasks, today as today_svc};
use crate::state::{mutate, AppState};
use crate::util::{parse_date, today};

#[tauri::command]
pub async fn get_today(state: State<'_, AppState>) -> AppResult<TodayView> {
    // May create today's plan (a write), but no sync kick or tray refresh: this runs on every UI
    // refresh, and the periodic sync uploads a new day's plan anyway.
    state.db.tx(|tx| today_svc::view(tx, &state.device_id, Local::now()))
}

#[tauri::command]
pub async fn set_day_mode(app: AppHandle, date: String, mode: StudyMode) -> AppResult<()> {
    let day = parse_date(&date).ok_or_else(|| AppError::Validation("Invalid date".into()))?;
    mutate(&app, |tx| crate::services::review::plan_day(tx, day, mode, today()))
}

#[tauri::command]
pub async fn create_task(app: AppHandle, input: NewTask) -> AppResult<Task> {
    mutate(&app, |tx| tasks::create(tx, &input))
}

#[tauri::command]
pub async fn update_task(app: AppHandle, id: String, patch: TaskPatch) -> AppResult<Task> {
    mutate(&app, |tx| tasks::update(tx, &id, &patch))
}

#[tauri::command]
pub async fn complete_task(app: AppHandle, state: State<'_, AppState>, input: CompleteTaskInput) -> AppResult<Task> {
    mutate(&app, |tx| tasks::complete(tx, &state.device_id, &input, today(), Utc::now()))
}

#[tauri::command]
pub async fn reopen_task(app: AppHandle, id: String) -> AppResult<Task> {
    mutate(&app, |tx| tasks::reopen(tx, &id))
}

#[tauri::command]
pub async fn skip_task(app: AppHandle, id: String) -> AppResult<Task> {
    mutate(&app, |tx| tasks::skip(tx, &id))
}

#[tauri::command]
pub async fn move_task(app: AppHandle, id: String, date: Option<String>, slot: Option<Slot>) -> AppResult<Task> {
    mutate(&app, |tx| tasks::move_to(tx, &id, date, slot))
}

#[tauri::command]
pub async fn delete_task(app: AppHandle, id: String) -> AppResult<()> {
    mutate(&app, |tx| tasks::delete(tx, &id))
}

#[tauri::command]
pub async fn reorder_tasks(app: AppHandle, ids: Vec<String>) -> AppResult<()> {
    mutate(&app, |tx| tasks::reorder(tx, &ids))
}

#[tauri::command]
pub async fn list_carryover(state: State<'_, AppState>) -> AppResult<Vec<Task>> {
    state.db.read(|c| tasks::carryover(c, today()))
}

#[tauri::command]
pub async fn list_backlog(state: State<'_, AppState>) -> AppResult<Vec<Task>> {
    state.db.read(tasks::backlog)
}

#[tauri::command]
pub async fn list_day_tasks(state: State<'_, AppState>, date: String) -> AppResult<Vec<Task>> {
    let day = parse_date(&date).ok_or_else(|| AppError::Validation("Invalid date".into()))?;
    state.db.read(|c| tasks::for_date(c, day))
}

#[tauri::command]
pub async fn start_focus(app: AppHandle, state: State<'_, AppState>, task_id: String) -> AppResult<()> {
    mutate(&app, |tx| sessions::start(tx, &state.device_id, &task_id, today(), Utc::now()).map(|_| ()))
}

/// Menu mode (decision 0001): start a focus session on a track's current step.
#[tauri::command]
pub async fn start_track(app: AppHandle, state: State<'_, AppState>, track: String) -> AppResult<()> {
    mutate(&app, |tx| crate::services::menu::start(tx, &state.device_id, &track, today(), Utc::now()).map(|_| ()))
}

#[tauri::command]
pub async fn pause_focus(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    mutate(&app, |tx| sessions::pause(tx, &state.device_id, Utc::now()))
}

#[tauri::command]
pub async fn resume_focus(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    mutate(&app, |tx| sessions::resume(tx, &state.device_id, Utc::now()))
}

/// Ends the timer and keeps the time; the task stays open.
#[tauri::command]
pub async fn stop_focus(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    mutate(&app, |tx| sessions::finish(tx, &state.device_id, SessionState::Stopped, Utc::now()).map(|_| ()))
}

/// Ends the timer and discards the time.
#[tauri::command]
pub async fn abandon_focus(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    mutate(&app, |tx| sessions::finish(tx, &state.device_id, SessionState::Abandoned, Utc::now()).map(|_| ()))
}

#[tauri::command]
pub async fn get_plan_mode(state: State<'_, AppState>, date: String) -> AppResult<Option<StudyMode>> {
    let day = parse_date(&date).ok_or_else(|| AppError::Validation("Invalid date".into()))?;
    state.db.read(|c| Ok(planner::get_plan(c, day)?.map(|p| p.mode)))
}

#[tauri::command]
pub async fn get_study_setup(state: State<'_, AppState>) -> AppResult<StudySetupView> {
    state.db.read(|c| crate::services::setup::view(c, today()))
}

/// Saves the setup and re-plans today's untouched tasks from it.
#[tauri::command]
pub async fn save_study_setup(app: AppHandle, input: StudySetupInput) -> AppResult<StudySetupView> {
    mutate(&app, |tx| crate::services::setup::apply(tx, &input, today()))
}

/// Bounces the Dock icon (macOS) or flashes the taskbar button (Windows) until the window is focused.
#[tauri::command]
pub async fn request_attention(app: AppHandle) -> AppResult<()> {
    crate::notifications::attention(&app);
    Ok(())
}

#[tauri::command]
pub async fn get_my_plan(state: State<'_, AppState>) -> AppResult<MyPlanView> {
    state.db.read(crate::services::plan_steps::view)
}

/// Parses the CSV and reports what an import would set, without changing anything.
#[tauri::command]
pub async fn preview_plan_csv(state: State<'_, AppState>, text: String) -> AppResult<PlanImport> {
    state.db.read(|c| crate::services::plan_steps::preview(c, &text, today()))
}

/// Replaces the tracks in the CSV with its steps and re-plans today's untouched tasks.
#[tauri::command]
pub async fn import_plan_csv(app: AppHandle, text: String) -> AppResult<PlanImport> {
    mutate(&app, |tx| crate::services::plan_steps::import(tx, &text, today()))
}

/// Ticks or unticks a plan step; Today re-plans its untouched tasks.
#[tauri::command]
pub async fn set_plan_step_status(app: AppHandle, id: String, status: StepStatus) -> AppResult<()> {
    mutate(&app, |tx| crate::services::plan_steps::set_step_status(tx, &id, status, today()))
}

/// Clears every tick so the plan starts again from today.
#[tauri::command]
pub async fn reset_plan_progress(app: AppHandle) -> AppResult<()> {
    mutate(&app, |tx| crate::services::plan_steps::reset_progress(tx, today()))
}

#[tauri::command]
pub async fn clear_plan_track(app: AppHandle, track: String) -> AppResult<()> {
    mutate(&app, |tx| crate::services::plan_steps::clear_track(tx, &track, today()))
}

/// Writes the sample plan CSV where the user chose to save it.
#[tauri::command]
pub async fn save_plan_sample(path: String) -> AppResult<()> {
    if !path.to_lowercase().ends_with(".csv") {
        return Err(AppError::Validation("Save the sample as a .csv file.".into()));
    }
    std::fs::write(&path, crate::services::plan_steps::SAMPLE_CSV).map_err(|e| AppError::Platform(format!("Could not save the sample: {e}")))
}

#[tauri::command]
pub async fn get_progress(state: State<'_, AppState>) -> AppResult<ProgressView> {
    state.db.read(|c| crate::services::progress::compute(c, today()))
}

#[tauri::command]
pub async fn set_target_date(app: AppHandle, date: String) -> AppResult<()> {
    mutate(&app, |tx| crate::services::progress::set_target_date(tx, &date, today()))
}

/// Minimum, Low, Normal or High for a day (High = Normal plus one extra plan task).
#[tauri::command]
pub async fn set_day_level(app: AppHandle, date: String, level: String) -> AppResult<()> {
    let day = parse_date(&date).ok_or_else(|| AppError::Validation("Invalid date".into()))?;
    mutate(&app, |tx| crate::services::day_level::set(tx, day, &level, today()))
}

/// "Add 30 min" after the day's blocks are all done: the next plan step, or revision without a plan.
#[tauri::command]
pub async fn add_bonus_session(app: AppHandle, date: String) -> AppResult<()> {
    let day = parse_date(&date).ok_or_else(|| AppError::Validation("Invalid date".into()))?;
    mutate(&app, |tx| crate::services::day_level::add_extra(tx, day, 30).map(|_| ()))
}
