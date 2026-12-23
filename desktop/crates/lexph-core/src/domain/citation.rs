//! Builds the stored [`Citation`] of a passage: a law, a decision or a document page. The title is
//! capped at 200 and the quote at 4000 UTF-16 units, and `\r\n` becomes `\n` in the quote.

use crate::domain::model_request::{AttachedDoc, SearchResult};
use crate::domain::pages::PageText;
use crate::limits::{MAX_DOC_TITLE, MAX_QUOTE};
use crate::model::{Citation, CitationKind};
use crate::util::text::truncate_utf16;

/// Title used when a result has none.
pub const FALLBACK_TITLE: &str = "Document";

/// Numbers (`n` is 1-based) a law or decision a search found.
#[must_use]
pub fn found_citation(n: u32, kind: CitationKind, result: &SearchResult) -> Citation {
    let title = if result.title.is_empty() {
        FALLBACK_TITLE
    } else {
        &result.title
    };
    Citation {
        n,
        doc_id: None,
        doc_title: truncate_utf16(title, MAX_DOC_TITLE).to_owned(),
        page: None,
        end_page: None,
        quote: quote(&result.text),
        kind,
        source_url: Some(result.source.clone()),
    }
}

/// Numbers (`n` is 1-based) a page of an attached document.
#[must_use]
pub fn page_citation(n: u32, doc: &AttachedDoc, page: &PageText) -> Citation {
    Citation {
        n,
        doc_id: Some(doc.doc_id.clone()),
        doc_title: truncate_utf16(&doc.title, MAX_DOC_TITLE).to_owned(),
        page: Some(page.page),
        end_page: Some(page.page),
        quote: quote(&page.text),
        kind: CitationKind::Doc,
        source_url: None,
    }
}

fn quote(cited_text: &str) -> String {
    let normalised = cited_text.replace("\r\n", "\n").replace('\r', "\n");
    truncate_utf16(&normalised, MAX_QUOTE).to_owned()
}
