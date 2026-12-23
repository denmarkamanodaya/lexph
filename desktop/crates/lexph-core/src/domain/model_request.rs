//! What the ask use case sends to the answer model and what comes back
//! (docs/desktop/phases/phase-10-claude-subscription.md §1–§3). The model runs its own tool loop and
//! calls back into the use case for each tool (`ports::AnswerHandler`).

use crate::domain::pages::PageRange;
use crate::model::{Role, Usage};

/// One attached document: a whole doc or one part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedDoc {
    /// Library doc id.
    pub doc_id: String,
    /// Library title (citations and the model see this).
    pub title: String,
    /// The attached pages, by original page number.
    pub pages: PageRange,
}

/// One turn of the conversation sent to the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelTurn {
    /// Who spoke.
    pub role: Role,
    /// What was said.
    pub text: String,
}

/// What a tool call returns to the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolAnswer {
    /// Passages in rank order, each with the id the model cites it by, and an optional note.
    Passages(Vec<Passage>),
    /// A refused or failed call (bad input, unknown tool, over the cap, index failure).
    Error(String),
    /// A search that found nothing: this short text names what was searched.
    Nothing(&'static str),
}

/// One citable passage as the model sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passage {
    /// The id the model cites it by (`domain::passage_ids`).
    pub id: String,
    /// Title, for example `"RA 9262 · Sec. 26"` or `"People v. Cruz, page 3"`.
    pub title: String,
    /// The passage text.
    pub text: String,
}

/// The arguments of one `search_ph_laws` call as the model sent them, unvalidated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawSearchInput {
    /// Search text.
    pub query: Option<String>,
    /// Law to restrict to, e.g. `RA 9262`.
    pub law_number: Option<String>,
    /// Earliest approval year.
    pub year_from: Option<i64>,
    /// Latest approval year.
    pub year_to: Option<i64>,
    /// Most results.
    pub limit: Option<i64>,
}

/// The arguments of one `get_law_article` call as the model sent them, unvalidated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawArticleInput {
    /// The law, e.g. `RA 9262` or `Constitution`.
    pub law_number: Option<String>,
    /// The provision, e.g. `Sec. 5`.
    pub article: Option<String>,
}

/// The arguments of one `search_ph_cases` call as the model sent them, unvalidated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawCaseSearchInput {
    /// Search text.
    pub query: Option<String>,
    /// Earliest promulgation year.
    pub year_from: Option<i64>,
    /// Latest promulgation year.
    pub year_to: Option<i64>,
    /// Most results.
    pub limit: Option<i64>,
}

/// The arguments of one `get_case` call as the model sent them, unvalidated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawGetCaseInput {
    /// The decision: a case id or a G.R. number.
    pub case: Option<String>,
    /// What to look for in it.
    pub focus: Option<String>,
}

/// The arguments of one `search_document` call as the model sent them, unvalidated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawDocSearchInput {
    /// Which attached document, e.g. `D1`.
    pub document: Option<String>,
    /// Search text.
    pub query: Option<String>,
    /// Most pages.
    pub limit: Option<i64>,
}

/// The arguments of one `read_document_pages` call as the model sent them, unvalidated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawReadPagesInput {
    /// Which attached document, e.g. `D1`.
    pub document: Option<String>,
    /// First page.
    pub from_page: Option<i64>,
    /// Last page.
    pub to_page: Option<i64>,
}

/// One tool call as the adapter read it; core validates the values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolInput {
    /// `search_ph_laws`.
    SearchLaws(RawSearchInput),
    /// `get_law_article`.
    GetLawArticle(RawArticleInput),
    /// `search_ph_cases`.
    SearchCases(RawCaseSearchInput),
    /// `get_case`.
    GetCase(RawGetCaseInput),
    /// `search_document`.
    SearchDocument(RawDocSearchInput),
    /// `read_document_pages`.
    ReadPages(RawReadPagesInput),
    /// A known tool whose input was not an object of the expected field types.
    Malformed(String),
    /// A tool this app does not offer.
    Unknown(String),
}

/// One law or decision found by a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    /// Official source link.
    pub source: String,
    /// Title, for example `"RA 9262 · Sec. 26"`.
    pub title: String,
    /// The article text.
    pub text: String,
}

/// One question for the answer model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRequest {
    /// Model id (already allowlisted).
    pub model: String,
    /// Alternating turns that start and end with a user turn.
    pub turns: Vec<ModelTurn>,
    /// The attached documents; the model names them `D1`, `D2`, ... in this order.
    pub docs: Vec<AttachedDoc>,
    /// Whether the statute tools are offered.
    pub statutes_on: bool,
    /// Whether the case tools are offered (Phase 7).
    pub cases_on: bool,
}

/// How a finished answer ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnswerEnd {
    /// Token usage of the whole answer.
    pub usage: Usage,
    /// `end_turn`, `max_tokens`, `refusal`, ...; `None` when none was reported.
    pub stop_reason: Option<String>,
}

/// Suggested follow-up questions and what the call cost.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FollowUps {
    /// Validated questions (possibly none).
    pub questions: Vec<String>,
    /// Usage, when the call returned a message.
    pub usage: Option<Usage>,
}
