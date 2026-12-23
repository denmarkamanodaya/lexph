//! `LopdfTextReader`: the `PdfTextReader` port on lopdf
//! (docs/desktop/phases/phase-10-claude-subscription.md §4). A page whose text cannot be read comes
//! back blank, so one bad page never costs the whole document.

use lexph_core::error::{AppError, AppResult, ErrorCode};
use lexph_core::ports::PdfTextReader;
use lopdf::Document;

/// Reads PDF text with lopdf.
#[derive(Debug, Default, Clone, Copy)]
pub struct LopdfTextReader;

fn invalid(message: &str) -> AppError {
    AppError::new(ErrorCode::UploadInvalid, message)
}

/// Loads a PDF, refusing an unreadable, encrypted or empty one.
fn load(pdf: &[u8]) -> AppResult<Document> {
    let doc = Document::load_mem(pdf).map_err(|_| invalid("the file is not a readable PDF"))?;
    if doc.is_encrypted() {
        return Err(invalid("the PDF is encrypted"));
    }
    if doc.get_pages().is_empty() {
        return Err(invalid("the PDF has no pages"));
    }
    Ok(doc)
}

impl PdfTextReader for LopdfTextReader {
    fn page_texts(&self, pdf: &[u8]) -> AppResult<Vec<String>> {
        let doc = load(pdf)?;
        // Recovery: a page lopdf cannot decode is stored blank; the model is then told that the
        // page has no readable text.
        let text = |page: &u32| doc.extract_text(&[*page]).unwrap_or_default();
        Ok(doc.get_pages().keys().map(text).collect())
    }
}
