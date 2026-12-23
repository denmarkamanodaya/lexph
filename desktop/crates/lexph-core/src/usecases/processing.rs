//! Document processing (docs/desktop/phases/phase-10-claude-subscription.md §4): the text of a
//! confirmed doc is read on this Mac, page by page, and stored; then the doc is `ready`. Nothing is
//! uploaded. Any failure marks the doc `failed`. Runs off the command thread (the app spawns it).

use crate::error::AppResult;
use crate::limits::MAX_PROCESSING_ATTEMPTS;
use crate::model::{Doc, DocStatus};
use crate::ports::{DocPatch, DocStore, FileStore, PageStore, PdfTextReader};

/// What processing needs.
pub struct ProcessingDeps<'a> {
    /// Documents.
    pub docs: &'a dyn DocStore,
    /// Local PDF bytes.
    pub files: &'a dyn FileStore,
    /// Reads the text of a PDF.
    pub reader: &'a dyn PdfTextReader,
    /// Where the page texts are kept.
    pub pages: &'a dyn PageStore,
}

/// Reads and stores the page texts; returns the patch that makes the doc ready.
fn prepare(deps: &ProcessingDeps<'_>, doc_id: &str) -> AppResult<DocPatch> {
    let pdf = deps.files.read_stored(doc_id, None)?;
    let texts = deps.reader.page_texts(&pdf)?;
    deps.pages.replace_pages(doc_id, &texts)?;
    Ok(DocPatch {
        status: Some(DocStatus::Ready),
        page_count: Some(u32::try_from(texts.len()).unwrap_or(u32::MAX)),
        ..DocPatch::default()
    })
}

/// Writes `patch` at the doc's current version (a rename may have moved it meanwhile).
fn patch_now(docs: &dyn DocStore, doc_id: &str, patch: &DocPatch) -> AppResult<Doc> {
    let current = docs.get_doc(doc_id)?;
    docs.update_doc(doc_id, patch, current.version)
}

/// Processes one doc in `processing`: read its text, then `ready`. A doc in any other state is
/// returned unchanged.
///
/// # Errors
/// The failure that stopped it. The doc is then `failed` (best effort: a doc deleted meanwhile
/// stays deleted).
pub fn process_doc(deps: &ProcessingDeps<'_>, doc_id: &str) -> AppResult<Doc> {
    let found = deps.docs.get_doc(doc_id)?;
    if found.value.status != DocStatus::Processing {
        return Ok(found.value);
    }
    // Counted before any work, so a run that crashes the app still uses up its attempt.
    let attempt = DocPatch {
        processing_attempts: Some(found.value.processing_attempts + 1),
        ..DocPatch::default()
    };
    deps.docs.update_doc(doc_id, &attempt, found.version)?;
    let outcome = prepare(deps, doc_id).and_then(|p| patch_now(deps.docs, doc_id, &p));
    outcome.inspect_err(|_| {
        let failed = DocPatch {
            status: Some(DocStatus::Failed),
            ..DocPatch::default()
        };
        // Recovery: the processing failure is what the caller reports; if marking `failed` also
        // fails (the doc was deleted meanwhile), there is nothing left to mark.
        let _marked = patch_now(deps.docs, doc_id, &failed);
    })
}

/// Docs to process when the app starts: any left in `processing` with fewer than
/// [`MAX_PROCESSING_ATTEMPTS`] runs (one left after its attempts is marked `failed` instead, so a
/// doc that crashes the app cannot loop), and any `ready` doc without page texts (made by a
/// version before 0.4), which is moved back to `processing` with its attempts reset. Returns
/// their ids.
///
/// # Errors
/// Store failures.
pub fn docs_to_resume(docs: &dyn DocStore, pages: &dyn PageStore) -> AppResult<Vec<String>> {
    let mut ids = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let page = docs.list_docs(cursor.as_deref(), crate::limits::DOCS_PAGE_SIZE)?;
        for doc in &page.items {
            if needs_resume(docs, pages, doc)? {
                ids.push(doc.id.clone());
            }
        }
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => return Ok(ids),
        }
    }
}

fn needs_resume(docs: &dyn DocStore, pages: &dyn PageStore, doc: &Doc) -> AppResult<bool> {
    let set = |status: DocStatus, attempts: Option<u32>| DocPatch {
        status: Some(status),
        processing_attempts: attempts,
        ..DocPatch::default()
    };
    match doc.status {
        DocStatus::Processing if doc.processing_attempts < MAX_PROCESSING_ATTEMPTS => Ok(true),
        DocStatus::Processing => {
            patch_now(docs, &doc.id, &set(DocStatus::Failed, None)).map(|_| false)
        }
        DocStatus::Ready if pages.page_total(&doc.id)? == 0 => {
            patch_now(docs, &doc.id, &set(DocStatus::Processing, Some(0))).map(|_| true)
        }
        _ => Ok(false),
    }
}
