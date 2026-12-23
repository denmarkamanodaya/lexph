//! The answer while it streams: text pieces, tool calls and passage marks become one draft with
//! numbered citations (docs/desktop/phases/phase-10-claude-subscription.md §3). A passage is numbered
//! when it is first cited and keeps its number; a mark that names no passage is dropped.

use super::tools::{Found, Outcome, Tools};
use super::{Answer, AskDeps};
use crate::domain::doc_tools::NO_TEXT;
use crate::domain::model_request::{AnswerEnd, ModelRequest, Passage, ToolAnswer, ToolInput};
use crate::domain::passage_ids::{MarkScanner, Scanned, passage_id};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::limits::MAX_CITATIONS;
use crate::model::Citation;
use crate::ports::{AnswerHandler, AnswerSink, CancelSignal};

/// What the answer produced so far.
struct Draft<'a> {
    text: String,
    citations: Vec<Citation>,
    /// Every passage sent to the model, by passage index; its card has number 0 until cited.
    passages: Vec<Citation>,
    marks: MarkScanner,
    tools: Tools<'a>,
    sink: &'a mut dyn AnswerSink,
}

impl Draft<'_> {
    fn show(&mut self, text: &str) {
        self.text.push_str(text);
        self.sink.text(text);
    }

    fn cite(&mut self, index: usize) {
        let Some(card) = self.passages.get_mut(index) else {
            return;
        };
        if card.n > 0 {
            let marker = format!(" [{}]", card.n);
            self.show(&marker);
        } else if self.citations.len() < MAX_CITATIONS {
            card.n = u32::try_from(self.citations.len() + 1).unwrap_or(u32::MAX);
            // The sink shows a new citation's number itself (the web appends ` [n]`).
            let marker = format!(" [{}]", card.n);
            self.text.push_str(&marker);
            self.sink.citation(card);
            self.citations.push(card.clone());
        }
    }

    fn add(&mut self, scanned: Vec<Scanned>) {
        for piece in scanned {
            match piece {
                Scanned::Text(text) => self.show(&text),
                Scanned::Mark(index) => self.cite(index),
            }
        }
    }

    /// Records a passage and returns it with its id, as the model sees it.
    fn offer(&mut self, found: Found) -> Passage {
        self.passages.push(found.card);
        let text = if found.text.trim().is_empty() {
            NO_TEXT.to_owned()
        } else {
            found.text
        };
        Passage {
            id: passage_id(self.passages.len() - 1),
            title: found.title,
            text,
        }
    }
}

impl AnswerHandler for Draft<'_> {
    fn text(&mut self, piece: &str) {
        let scanned = self.marks.push(piece);
        self.add(scanned);
    }

    fn call(&mut self, input: &ToolInput) -> ToolAnswer {
        match self.tools.run(input, self.sink) {
            Outcome::Refused(message) => ToolAnswer::Error(message),
            Outcome::Nothing(text) => ToolAnswer::Nothing(text),
            Outcome::Found(found) => {
                ToolAnswer::Passages(found.into_iter().map(|f| self.offer(f)).collect())
            }
        }
    }
}

fn cancelled() -> AppError {
    AppError::new(ErrorCode::UpstreamUnavailable, "the answer was cancelled")
}

/// Streams the answer, running its tool calls, into one [`Answer`].
pub(super) fn answer(
    deps: &AskDeps<'_>,
    request: ModelRequest,
    (sink, cancel): (&mut dyn AnswerSink, &dyn CancelSignal),
) -> Answer {
    let mut draft = Draft {
        text: String::new(),
        citations: vec![],
        passages: vec![],
        marks: MarkScanner::default(),
        tools: Tools {
            law: deps.law.filter(|_| request.statutes_on),
            cases: deps.cases.filter(|_| request.cases_on),
            pages: deps.pages,
            docs: request.docs.clone(),
            index_calls: 0,
            doc_calls: 0,
        },
        sink,
    };
    let end = deps.model.stream(&request, &mut draft, cancel);
    let rest = draft.marks.finish();
    draft.add(rest);
    Answer {
        text: draft.text,
        citations: draft.citations,
        end: unless_cancelled(end, cancel),
        model: request.model,
    }
}

/// A cancel that lands after the last event still ends the answer as a failure.
fn unless_cancelled(end: AppResult<AnswerEnd>, cancel: &dyn CancelSignal) -> AppResult<AnswerEnd> {
    if cancel.is_cancelled() && end.is_ok() {
        Err(cancelled())
    } else {
        end
    }
}
