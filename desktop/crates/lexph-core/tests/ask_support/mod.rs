//! Shared setup for the ask use-case tests: ids, a recording sink and scripted answers.
#![allow(dead_code)] // each test file uses a different subset

use lexph_core::domain::model_request::{
    AnswerEnd, Passage, RawSearchInput, ToolAnswer, ToolInput,
};
use lexph_core::error::AppError;
use lexph_core::model::Citation;
use lexph_core::ports::{AnswerSink, ChatStore, NeverCancelled, SearchKind};
use lexph_core::usecases::ask::{AskOutcome, Question, ask};
use lexph_testkit::builders::chat;
use lexph_testkit::fakes::{
    CancelFlag, MemoryCaseSearch, MemoryLawSearch, Script, ScriptedModel, Step,
};
use lexph_testkit::world::{ANSWER_USAGE, START_MS, World};

pub const C: &str = "00000000000000c1";
pub const D: &str = "00000000000000d1";
pub const P: &str = "00000000000000d2";

/// Records what the use case pushed; optionally cancels when the first text arrives.
#[derive(Default)]
pub struct Recorder<'a> {
    pub events: Vec<String>,
    pub citations: Vec<Citation>,
    pub cancel_on_text: Option<&'a CancelFlag>,
}

impl AnswerSink for Recorder<'_> {
    fn open(&mut self) {
        self.events.push("open".into());
    }
    fn text(&mut self, text: &str) {
        self.events.push(format!("text:{text}"));
        if let Some(flag) = self.cancel_on_text {
            flag.cancel();
        }
    }
    fn citation(&mut self, citation: &Citation) {
        self.events.push(format!("citation:{}", citation.n));
        self.citations.push(citation.clone());
    }
    fn follow_ups(&mut self, questions: &[String]) {
        self.events.push(format!("followups:{}", questions.len()));
    }
    fn search(&mut self, query: &str, count: usize, kind: SearchKind) {
        self.events
            .push(format!("search:{query}:{count}:{}", kind.as_str()));
    }
}

pub fn world_with_chat(doc_ids: &[&str]) -> World {
    let w = World::new();
    w.store
        .create_chat(&chat(C, START_MS - 1000, doc_ids))
        .unwrap();
    w
}

pub fn q(text: &str) -> Question<'_> {
    Question {
        chat_id: C,
        text,
        model: None,
    }
}

pub fn run(w: &World, text: &str, sink: &mut Recorder<'_>) -> Result<AskOutcome, AppError> {
    ask(&w.ask(), q(text), sink, &NeverCancelled)
}

/// Text the model streams.
pub fn say(text: &str) -> Step {
    Step::Text(text.into())
}

/// A script that plays `steps` and stops with `stop`.
pub fn script(steps: Vec<Step>, stop: &str) -> Script {
    Script {
        steps,
        end: Ok(AnswerEnd {
            usage: ANSWER_USAGE,
            stop_reason: Some(stop.into()),
        }),
    }
}

/// A `search_ph_laws` call.
pub fn search_laws(query: &str) -> Step {
    Step::Call(ToolInput::SearchLaws(RawSearchInput {
        query: Some(query.into()),
        ..RawSearchInput::default()
    }))
}

/// A world with both indexes installed, one chat, and a model that plays `steps`.
pub fn world_playing(doc_ids: &[&str], steps: Vec<Step>) -> World {
    let mut w = world_with_chat(doc_ids);
    w.law = Some(MemoryLawSearch::sample());
    w.cases = Some(MemoryCaseSearch::sample());
    w.model = ScriptedModel::new(script(steps, "end_turn"));
    w
}

/// The passages of a tool answer.
pub fn passages(answer: &ToolAnswer) -> &[Passage] {
    match answer {
        ToolAnswer::Passages(p) => p,
        other => panic!("passages, not {other:?}"),
    }
}

/// Whether a tool answer is an error that mentions `part`.
pub fn is_error(answer: &ToolAnswer, part: &str) -> bool {
    matches!(answer, ToolAnswer::Error(m) if m.contains(part))
}
