//! Fakes of the processing ports: a text reader over a tiny fake PDF format, and a logger that
//! records warnings.

use lexph_core::error::{AppError, AppResult, ErrorCode};
use lexph_core::ports::{Logger, PdfTextReader};
use std::sync::{Mutex, PoisonError};

const FAKE_MAGIC: &str = "%PDF-FAKE\n";
const PAGE_BREAK: char = '\u{c}';

/// A fake PDF whose pages hold `texts`.
#[must_use]
pub fn fake_pdf(texts: &[&str]) -> Vec<u8> {
    let pages = texts.join(&PAGE_BREAK.to_string());
    format!("{FAKE_MAGIC}{pages}").into_bytes()
}

/// Reads [`fake_pdf`] files.
#[derive(Debug, Default, Clone, Copy)]
pub struct FakeTextReader;

impl PdfTextReader for FakeTextReader {
    fn page_texts(&self, pdf: &[u8]) -> AppResult<Vec<String>> {
        std::str::from_utf8(pdf)
            .ok()
            .and_then(|text| text.strip_prefix(FAKE_MAGIC))
            .map(|pages| pages.split(PAGE_BREAK).map(str::to_owned).collect())
            .ok_or_else(|| AppError::new(ErrorCode::UploadInvalid, "not a fake PDF"))
    }
}

/// Records every warning as `(event, reason)`.
#[derive(Debug, Default)]
pub struct MemoryLogger(Mutex<Vec<(String, String)>>);

impl MemoryLogger {
    /// The warnings so far.
    #[must_use]
    pub fn warnings(&self) -> Vec<(String, String)> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Logger for MemoryLogger {
    fn warn(&self, event: &str, reason: &str) {
        let mut lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        lines.push((event.to_owned(), reason.to_owned()));
    }
}
