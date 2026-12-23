//! Ports of document processing: the PDF text reader, the store of page texts and the warning log
//! for best-effort steps (docs/desktop/phases/phase-10-claude-subscription.md §4).

use crate::domain::pages::{PageRange, PageText};
use crate::error::AppResult;

/// Reads the text of a PDF on this Mac.
pub trait PdfTextReader: Send + Sync {
    /// The text of every page, in page order; blank for a page without readable text.
    ///
    /// # Errors
    /// `UPLOAD_INVALID` for bytes that are not a readable, unencrypted PDF with at least one page.
    fn page_texts(&self, pdf: &[u8]) -> AppResult<Vec<String>>;
}

/// Keeps the page texts of library documents. Removing a doc removes its pages.
pub trait PageStore: Send + Sync {
    /// Replaces every page of `doc_id`; `texts[0]` is page 1.
    ///
    /// # Errors
    /// `INTERNAL` when the doc does not exist or on a storage failure.
    fn replace_pages(&self, doc_id: &str, texts: &[String]) -> AppResult<()>;
    /// How many pages are stored for `doc_id`.
    ///
    /// # Errors
    /// `INTERNAL` on a storage failure.
    fn page_total(&self, doc_id: &str) -> AppResult<u32>;
    /// The stored pages of `doc_id` inside `range`, in page order.
    ///
    /// # Errors
    /// `INTERNAL` on a storage failure.
    fn read_pages(&self, doc_id: &str, range: PageRange) -> AppResult<Vec<PageText>>;
}

/// Records warnings about best-effort steps. Never receives prompts, answers, titles or tokens.
pub trait Logger: Send + Sync {
    /// One warning line: a dotted event name and a short reason (an error code or outcome).
    fn warn(&self, event: &str, reason: &str);
}
