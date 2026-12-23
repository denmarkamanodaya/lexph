//! `SettingsStore` on `MemoryStore`.

use super::memory_store::MemoryStore;
use lexph_core::error::AppResult;
use lexph_core::ports::SettingsStore;

impl SettingsStore for MemoryStore {
    fn daily_question_cap(&self) -> AppResult<Option<u32>> {
        Ok(self.state().daily_question_cap)
    }

    fn set_daily_question_cap(&self, cap: u32) -> AppResult<()> {
        self.state().daily_question_cap = Some(cap);
        Ok(())
    }
}
