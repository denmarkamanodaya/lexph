//! Runs the model's tool calls: statutes, decisions and attached documents
//! (docs/desktop/phases/phase-10-claude-subscription.md §2). Every call is validated against core's
//! bounds, and the calls per question are capped: `MAX_TOOL_CALLS` for laws and decisions
//! together, `MAX_DOC_CALLS` for documents.

use crate::domain::case_tools::{CaseToolRun, NO_CASES_TEXT, case_result, view_result};
use crate::domain::citation::{found_citation, page_citation};
use crate::domain::doc_tools::{DocToolRun, NO_PAGES_TEXT, fitting};
use crate::domain::law::tools::{LawToolRun, NO_RESULTS_TEXT, article_results, search_result};
use crate::domain::model_request::{AttachedDoc, SearchResult, ToolInput};
use crate::domain::pages::{PageText, search_pages};
use crate::domain::tools::{ToolRun, validate};
use crate::error::AppResult;
use crate::limits::{MAX_DOC_CALLS, MAX_TOOL_CALLS};
use crate::model::{Citation, CitationKind};
use crate::ports::{AnswerSink, CaseSearch, LawSearch, PageStore, SearchKind};

/// Sent for a call made after its cap.
const OVER_CAP: &str = "The search limit for this question is reached. Answer with what you \
                        already have.";

/// A passage a tool found: its title and full text for the model, and its citation card (number
/// 0 until the model cites it).
pub(super) struct Found {
    pub(super) title: String,
    pub(super) text: String,
    pub(super) card: Citation,
}

/// What one call found, or the text that goes back instead.
pub(super) enum Outcome {
    Found(Vec<Found>),
    Nothing(&'static str),
    Refused(String),
}

/// The tools of one question. An index that is not offered is `None`.
pub(super) struct Tools<'a> {
    pub(super) law: Option<&'a dyn LawSearch>,
    pub(super) cases: Option<&'a dyn CaseSearch>,
    pub(super) pages: &'a dyn PageStore,
    pub(super) docs: Vec<AttachedDoc>,
    pub(super) index_calls: usize,
    pub(super) doc_calls: usize,
}

fn is_doc_call(input: &ToolInput) -> bool {
    matches!(
        input,
        ToolInput::SearchDocument(_) | ToolInput::ReadPages(_)
    )
}

fn unavailable(family: &str) -> Outcome {
    Outcome::Refused(format!(
        "{family} search is not available for this question."
    ))
}

/// The results as passages, `nothing` when there are none, or a refusal when the index failed.
fn outcome(found: AppResult<Vec<Found>>, index: &str, nothing: &'static str) -> Outcome {
    match found {
        // Recovery: the model answers without the index, and says so.
        Err(_) => Outcome::Refused(format!("The {index} index failed; answer without it.")),
        Ok(found) if found.is_empty() => Outcome::Nothing(nothing),
        Ok(found) => Outcome::Found(found),
    }
}

fn result_passage(kind: CitationKind, result: SearchResult) -> Found {
    let card = found_citation(0, kind, &result);
    Found {
        title: result.title,
        text: result.text,
        card,
    }
}

fn page_passage(doc: &AttachedDoc, page: PageText) -> Found {
    Found {
        title: format!("{}, page {}", doc.title, page.page),
        card: page_citation(0, doc, &page),
        text: page.text,
    }
}

impl Tools<'_> {
    /// Counts and runs one call; a refused call counts too, so a model that keeps sending bad
    /// input cannot loop.
    pub(super) fn run(&mut self, input: &ToolInput, sink: &mut dyn AnswerSink) -> Outcome {
        let (used, cap) = if is_doc_call(input) {
            (&mut self.doc_calls, MAX_DOC_CALLS)
        } else {
            (&mut self.index_calls, MAX_TOOL_CALLS)
        };
        if *used >= cap {
            return Outcome::Refused(OVER_CAP.to_owned());
        }
        *used += 1;
        match validate(input, &self.docs) {
            Err(message) => Outcome::Refused(message),
            Ok(ToolRun::Law(run)) => self
                .law
                .map_or_else(|| unavailable("Statute"), |law| run_law(law, &run, sink)),
            Ok(ToolRun::Case(run)) => self
                .cases
                .map_or_else(|| unavailable("Case"), |cases| run_case(cases, &run, sink)),
            Ok(ToolRun::Doc(run)) => self.run_doc(&run, sink),
        }
    }

    fn run_doc(&self, run: &DocToolRun, sink: &mut dyn AnswerSink) -> Outcome {
        let (DocToolRun::Search { doc, .. } | DocToolRun::Read { doc, .. }) = run;
        let doc = &self.docs[*doc];
        let pages = match run {
            DocToolRun::Search { query, limit, .. } => {
                self.pages.read_pages(&doc.doc_id, doc.pages).map(|all| {
                    let hits = search_pages(&all, query, *limit);
                    sink.search(query, hits.len(), SearchKind::Doc);
                    hits
                })
            }
            DocToolRun::Read { range, .. } => self.pages.read_pages(&doc.doc_id, *range),
        };
        let found = pages.map(|pages| {
            let fits = fitting(pages).into_iter();
            fits.map(|page| page_passage(doc, page)).collect()
        });
        outcome(found, "document", NO_PAGES_TEXT)
    }
}

/// Runs one validated statute call.
fn run_law(law: &dyn LawSearch, run: &LawToolRun, sink: &mut dyn AnswerSink) -> Outcome {
    let results = match run {
        LawToolRun::Search {
            query,
            filters,
            limit,
        } => law.search(query, filters, *limit).map(|hits| {
            let results: Vec<_> = hits.iter().filter_map(search_result).collect();
            sink.search(query, results.len(), SearchKind::Law);
            results
        }),
        LawToolRun::Article {
            law: target,
            article,
        } => law
            .get_article(*target, article)
            .map(|view| view.as_ref().map(article_results).unwrap_or_default()),
    };
    index_outcome(results, CitationKind::Law, "law", NO_RESULTS_TEXT)
}

/// Runs one validated case call.
fn run_case(cases: &dyn CaseSearch, run: &CaseToolRun, sink: &mut dyn AnswerSink) -> Outcome {
    let results = match run {
        CaseToolRun::Search {
            query,
            filters,
            limit,
        } => cases.search(query, filters, *limit).map(|hits| {
            let results: Vec<_> = hits
                .iter()
                .filter_map(|h| case_result(h, &h.excerpt))
                .collect();
            sink.search(query, results.len(), SearchKind::Case);
            results
        }),
        CaseToolRun::Get { case, focus } => cases
            .get_case(case, focus.as_deref())
            .map(|view| view.as_ref().and_then(view_result).into_iter().collect()),
    };
    index_outcome(results, CitationKind::Case, "case", NO_CASES_TEXT)
}

fn index_outcome(
    results: AppResult<Vec<SearchResult>>,
    kind: CitationKind,
    index: &str,
    nothing: &'static str,
) -> Outcome {
    let found = results.map(|all| all.into_iter().map(|r| result_passage(kind, r)).collect());
    outcome(found, index, nothing)
}
