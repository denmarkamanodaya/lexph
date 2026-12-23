//! Resolves a chat's attachment ids to the documents offered to the model, in the chat's order.

use crate::domain::attachment::{AttachmentTarget, attachment_target};
use crate::domain::model_request::AttachedDoc;
use crate::domain::pages::PageRange;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::ports::{DocStore, PageStore};
use crate::usecases::attachments::load_attachments;

fn not_usable() -> AppError {
    AppError::new(
        ErrorCode::DocNotFound,
        "an attached document is missing or still processing",
    )
}

/// One attached document per id. An id that is malformed, names a missing or not-ready doc or
/// part, or whose text was not read refuses the question, so the student never gets an answer
/// that silently ignored a document.
///
/// # Errors
/// `DOC_NOT_FOUND` for such an id; store failures.
pub(super) fn attached_docs(
    (docs, pages): (&dyn DocStore, &dyn PageStore),
    attachment_ids: &[String],
) -> AppResult<Vec<AttachedDoc>> {
    load_attachments(docs, attachment_ids)?
        .iter()
        .map(|l| {
            let r = l.reference.as_ref().ok_or_else(not_usable)?;
            let target = attachment_target(r, l.doc.as_ref()).ok_or_else(not_usable)?;
            to_attached(pages, &target)
        })
        .collect()
}

fn to_attached(pages: &dyn PageStore, target: &AttachmentTarget<'_>) -> AppResult<AttachedDoc> {
    let (AttachmentTarget::Whole(doc) | AttachmentTarget::Part(doc, _)) = target;
    let total = pages.page_total(&doc.id)?;
    let range = match target {
        AttachmentTarget::Whole(_) => PageRange {
            start_page: 1,
            end_page: total,
        },
        AttachmentTarget::Part(_, part) => PageRange {
            start_page: part.start_page,
            end_page: part.end_page.min(total),
        },
    };
    if range.end_page < range.start_page {
        return Err(not_usable());
    }
    Ok(AttachedDoc {
        doc_id: doc.id.clone(),
        title: doc.title.clone(),
        pages: range,
    })
}
