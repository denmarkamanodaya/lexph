//! One validation entry for every tool call: statute tools (`domain::law::tools`), case tools
//! (`domain::case_tools`) and document tools (`domain::doc_tools`). Pure.

use crate::domain::case_tools::{CaseToolRun, validate_case_search, validate_get_case};
use crate::domain::doc_tools::{DocToolRun, validate_doc_search, validate_read_pages};
use crate::domain::law::tools::{LawToolRun, validate as validate_law};
use crate::domain::model_request::{AttachedDoc, ToolInput};

/// A validated tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolRun {
    /// A statute tool call.
    Law(LawToolRun),
    /// A case tool call.
    Case(CaseToolRun),
    /// A document tool call.
    Doc(DocToolRun),
}

/// Checks any tool call against its schema bounds; `docs` are the attached documents.
///
/// # Errors
/// A short message for an `is_error` tool result.
pub fn validate(input: &ToolInput, docs: &[AttachedDoc]) -> Result<ToolRun, String> {
    match input {
        ToolInput::SearchCases(raw) => validate_case_search(raw).map(ToolRun::Case),
        ToolInput::GetCase(raw) => validate_get_case(raw).map(ToolRun::Case),
        ToolInput::SearchDocument(raw) => validate_doc_search(raw, docs).map(ToolRun::Doc),
        ToolInput::ReadPages(raw) => validate_read_pages(raw, docs).map(ToolRun::Doc),
        other => validate_law(other).map(ToolRun::Law),
    }
}
