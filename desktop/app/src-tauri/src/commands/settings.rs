//! `get_claude_status`, `get_settings` and `update_settings` (docs/contract.md "Desktop IPC";
//! docs/desktop/phases/phase-10-claude-subscription.md §5).

use super::{CommandResult, Shared, blocking};
use crate::composition::Composition;
use lexph_contracts::envelopes::{ClaudeStatusResponse, SettingsResponse};
use tauri::State;

/// Whether the user's Claude Code can answer, checked now.
///
/// # Errors
/// None today; every failed check is itself a status.
pub fn claude_status(app: &Composition) -> CommandResult<ClaudeStatusResponse> {
    Ok(ClaudeStatusResponse::from(app.claude_status()))
}

/// The user settings.
///
/// # Errors
/// `INTERNAL` on a storage failure.
pub fn settings(app: &Composition) -> CommandResult<SettingsResponse> {
    Ok(SettingsResponse {
        daily_question_cap: app.daily_question_cap()?,
    })
}

/// Saves a new daily question limit.
///
/// # Errors
/// `VALIDATION_FAILED` outside 1..=10000; `INTERNAL` on a storage failure.
pub fn update(app: &Composition, daily_question_cap: u32) -> CommandResult<SettingsResponse> {
    Ok(SettingsResponse {
        daily_question_cap: app.set_daily_question_cap(daily_question_cap)?,
    })
}

/// `get_claude_status {}`.
///
/// # Errors
/// Those of [`claude_status`], as an `ErrorDto`.
#[tauri::command]
pub async fn get_claude_status(app: State<'_, Shared>) -> CommandResult<ClaudeStatusResponse> {
    blocking(&app, claude_status).await
}

/// `get_settings {}`.
///
/// # Errors
/// Those of [`settings`], as an `ErrorDto`.
#[tauri::command]
pub async fn get_settings(app: State<'_, Shared>) -> CommandResult<SettingsResponse> {
    blocking(&app, settings).await
}

/// `update_settings {dailyQuestionCap}`.
///
/// # Errors
/// Those of [`update`], as an `ErrorDto`.
#[tauri::command]
pub async fn update_settings(
    app: State<'_, Shared>,
    daily_question_cap: u32,
) -> CommandResult<SettingsResponse> {
    blocking(&app, move |c| update(c, daily_question_cap)).await
}
