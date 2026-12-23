//! Port of the user settings (Phase 8): where the daily question limit is kept.

use crate::error::AppResult;

/// Keeps the user settings on this Mac.
pub trait SettingsStore: Send + Sync {
    /// The saved daily question limit, or `None` when the user never changed it.
    ///
    /// # Errors
    /// `INTERNAL` on a storage failure.
    fn daily_question_cap(&self) -> AppResult<Option<u32>>;
    /// Saves the daily question limit (already range-checked by the use case).
    ///
    /// # Errors
    /// `INTERNAL` on a storage failure.
    fn set_daily_question_cap(&self, cap: u32) -> AppResult<()>;
}
