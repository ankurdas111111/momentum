use tauri::{AppHandle, State};

use crate::error::{AppError, AppResult};
use crate::models::*;
use crate::services::{achievements, analytics, readiness, review};
use crate::state::{mutate, AppState};
use crate::util::{parse_date, today};

#[tauri::command]
pub async fn get_analytics(state: State<'_, AppState>, range_days: i32) -> AppResult<Analytics> {
    state.db.read(|c| analytics::compute(c, today(), range_days))
}

#[tauri::command]
pub async fn get_week_review(state: State<'_, AppState>, date: Option<String>) -> AppResult<WeekReview> {
    let day = match date {
        Some(d) => parse_date(&d).ok_or_else(|| AppError::Validation("Invalid date".into()))?,
        None => today(),
    };
    state.db.read(|c| review::compute(c, day, today()))
}

#[tauri::command]
pub async fn save_week_notes(app: AppHandle, notes: WeekNotes) -> AppResult<()> {
    mutate(&app, |tx| review::save_notes(tx, &notes))
}

#[tauri::command]
pub async fn list_achievements(state: State<'_, AppState>) -> AppResult<Vec<Achievement>> {
    state.db.read(|c| achievements::list(c, 50))
}

#[tauri::command]
pub async fn get_readiness(state: State<'_, AppState>) -> AppResult<ReadinessView> {
    state.db.read(|c| readiness::view(c, today()))
}

#[tauri::command]
pub async fn rate_readiness(app: AppHandle, key: String, score: i32) -> AppResult<()> {
    mutate(&app, |tx| readiness::rate(tx, &key, score, today()))
}
