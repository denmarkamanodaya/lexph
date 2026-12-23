//! The document tool rules (docs/desktop/phases/phase-10-claude-subscription.md §4): validating
//! `search_document` and `read_document_pages` input, and cutting pages to what one result may
//! hold. The model names an attached document `D1`, `D2`, ... in attachment order. Pure.

use crate::domain::model_request::{AttachedDoc, RawDocSearchInput, RawReadPagesInput};
use crate::domain::pages::{PageRange, PageText};
use crate::domain::tool_input::{bounded_text, limit, required_query};
use crate::limits::{DOC_PAGES_MAX, DOC_RESULT_CHARS, TOOL_DOCUMENT_MAX};

/// Sent when no page of a document matches the search.
pub const NO_PAGES_TEXT: &str =
    "No page of this document matches. Try other words, or read pages by number.";
/// Shown instead of the text of a page that has none.
pub const NO_TEXT: &str =
    "[This page has no readable text. It may be a scan, which LexPH cannot read yet.]";

/// A validated document tool call. `doc` is the position in the attached documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocToolRun {
    /// `search_document`.
    Search {
        /// Position in the attached documents.
        doc: usize,
        /// Trimmed search text.
        query: String,
        /// Most pages (1–8).
        limit: usize,
    },
    /// `read_document_pages`.
    Read {
        /// Position in the attached documents.
        doc: usize,
        /// The pages, by original page number.
        range: PageRange,
    },
}

/// The name the model uses for the document at `index` (0-based).
#[must_use]
pub fn document_label(index: usize) -> String {
    format!("D{}", index + 1)
}

/// The document a call names; with one document attached, the name may be left out.
fn document(name: Option<&str>, docs: &[AttachedDoc]) -> Result<usize, String> {
    let named = bounded_text(name, "document", TOOL_DOCUMENT_MAX)?;
    let found = match named {
        None if docs.len() == 1 => Some(0),
        None => None,
        Some(name) => (0..docs.len()).find(|i| document_label(*i).eq_ignore_ascii_case(&name)),
    };
    found.ok_or_else(|| {
        let known: Vec<_> = (0..docs.len()).map(document_label).collect();
        format!("document must be one of: {}", known.join(", "))
    })
}

/// Checks a `search_document` call.
///
/// # Errors
/// A short message for an error tool result.
pub fn validate_doc_search(
    raw: &RawDocSearchInput,
    docs: &[AttachedDoc],
) -> Result<DocToolRun, String> {
    Ok(DocToolRun::Search {
        doc: document(raw.document.as_deref(), docs)?,
        query: required_query(raw.query.as_deref())?,
        limit: limit(raw.limit)?,
    })
}

/// Checks a `read_document_pages` call: pages inside the attached range, at most
/// [`DOC_PAGES_MAX`] at a time. `to_page` defaults to `from_page` and is cut to the range.
///
/// # Errors
/// A short message for an error tool result.
pub fn validate_read_pages(
    raw: &RawReadPagesInput,
    docs: &[AttachedDoc],
) -> Result<DocToolRun, String> {
    let doc = document(raw.document.as_deref(), docs)?;
    let pages = docs[doc].pages;
    let bad = || {
        format!(
            "from_page and to_page must be within {}-{}",
            pages.start_page, pages.end_page
        )
    };
    let page = |n: i64| u32::try_from(n).map_err(|_| bad());
    let from = page(
        raw.from_page
            .ok_or_else(|| "from_page is required".to_owned())?,
    )?;
    let to = page(raw.to_page.unwrap_or(i64::from(from)))?;
    if !pages.contains(from) || to < from {
        return Err(bad());
    }
    let end_page = to.min(pages.end_page).min(from + DOC_PAGES_MAX - 1);
    let range = PageRange {
        start_page: from,
        end_page,
    };
    Ok(DocToolRun::Read { doc, range })
}

/// The leading pages whose text fits [`DOC_RESULT_CHARS`]; always at least one.
#[must_use]
pub fn fitting(pages: Vec<PageText>) -> Vec<PageText> {
    let mut used = 0;
    pages
        .into_iter()
        .enumerate()
        .take_while(|(i, p)| {
            used += p.text.chars().count();
            *i == 0 || used <= DOC_RESULT_CHARS
        })
        .map(|(_, p)| p)
        .collect()
}
