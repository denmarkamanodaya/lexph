//! `PageStore` on `MemoryStore`.

use super::memory_store::MemoryStore;
use lexph_core::domain::pages::{PageRange, PageText};
use lexph_core::error::{AppError, AppResult, ErrorCode};
use lexph_core::ports::PageStore;

impl PageStore for MemoryStore {
    fn replace_pages(&self, doc_id: &str, texts: &[String]) -> AppResult<()> {
        let mut state = self.state();
        if !state.docs.contains_key(doc_id) {
            return Err(AppError::new(ErrorCode::Internal, "no such doc"));
        }
        state.pages.insert(doc_id.to_owned(), texts.to_vec());
        Ok(())
    }

    fn page_total(&self, doc_id: &str) -> AppResult<u32> {
        let total = self.state().pages.get(doc_id).map_or(0, Vec::len);
        Ok(u32::try_from(total).unwrap_or(u32::MAX))
    }

    fn read_pages(&self, doc_id: &str, range: PageRange) -> AppResult<Vec<PageText>> {
        let state = self.state();
        let texts = state.pages.get(doc_id).into_iter().flatten();
        Ok((1u32..)
            .zip(texts)
            .filter(|(page, _)| range.contains(*page))
            .map(|(page, text)| PageText {
                page,
                text: text.clone(),
            })
            .collect())
    }
}
