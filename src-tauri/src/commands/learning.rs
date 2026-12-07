use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::models::*;
use crate::services::{dsa, ladder, learning, roadmap};
use crate::state::{mutate, AppState};
use crate::util::today;

#[tauri::command]
pub async fn get_roadmap(state: State<'_, AppState>) -> AppResult<Vec<PhaseView>> {
    state.db.read(|c| roadmap::view(c, today()))
}

#[tauri::command]
pub async fn list_items(state: State<'_, AppState>, kinds: Vec<ItemKind>) -> AppResult<Vec<LearningItem>> {
    state.db.read(|c| learning::list(c, &kinds, today()))
}

#[tauri::command]
pub async fn get_item(state: State<'_, AppState>, id: String) -> AppResult<LearningItem> {
    state.db.read(|c| learning::get(c, &id, today()))
}

#[tauri::command]
pub async fn get_ladders() -> AppResult<Vec<LadderInfo>> {
    Ok(ladder::all_ladders())
}

#[tauri::command]
pub async fn update_item(app: AppHandle, id: String, patch: ItemPatch) -> AppResult<LearningItem> {
    mutate(&app, |tx| learning::update(tx, &id, &patch, today()))
}

#[tauri::command]
pub async fn review_item(app: AppHandle, id: String, confidence: i32) -> AppResult<LearningItem> {
    mutate(&app, |tx| learning::mark_reviewed(tx, &id, confidence, today()))
}

#[tauri::command]
pub async fn create_item(app: AppHandle, input: NewItem) -> AppResult<LearningItem> {
    mutate(&app, |tx| learning::create(tx, &input, today()))
}

#[tauri::command]
pub async fn delete_item(app: AppHandle, id: String) -> AppResult<()> {
    mutate(&app, |tx| learning::delete(tx, &id))
}

#[tauri::command]
pub async fn get_dsa(state: State<'_, AppState>, filter: DsaFilter) -> AppResult<DsaOverview> {
    state.db.read(|c| dsa::overview(c, &filter, today()))
}

#[tauri::command]
pub async fn create_problem(app: AppHandle, input: NewProblem) -> AppResult<DsaProblem> {
    mutate(&app, |tx| dsa::create(tx, &input, today()))
}

#[tauri::command]
pub async fn update_problem(app: AppHandle, id: String, patch: ProblemPatch) -> AppResult<DsaProblem> {
    mutate(&app, |tx| dsa::update(tx, &id, &patch, today()))
}

#[tauri::command]
pub async fn delete_problem(app: AppHandle, id: String) -> AppResult<()> {
    mutate(&app, |tx| dsa::delete(tx, &id))
}

#[tauri::command]
pub async fn list_attempts(state: State<'_, AppState>, problem_id: String) -> AppResult<Vec<DsaAttempt>> {
    state.db.read(|c| dsa::attempts(c, &problem_id))
}

#[tauri::command]
pub async fn log_attempt(app: AppHandle, input: NewAttempt) -> AppResult<DsaProblem> {
    mutate(&app, |tx| dsa::log_attempt(tx, &input, today()))
}
