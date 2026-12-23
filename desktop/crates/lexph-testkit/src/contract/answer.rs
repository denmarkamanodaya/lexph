//! `AnswerModel` and `FollowUpSuggester` contracts.

use super::assert_code;
use crate::fakes::{CancelFlag, Script, Step};
use lexph_core::domain::model_request::{
    AnswerEnd, ModelRequest, ModelTurn, Passage, RawSearchInput, ToolAnswer, ToolInput,
};
use lexph_core::error::{AppError, ErrorCode};
use lexph_core::model::{Role, Usage};
use lexph_core::ports::{AnswerHandler, AnswerModel, FollowUpSuggester, NeverCancelled};

/// A small request with the statute tools on, as the ask use case builds it.
#[must_use]
pub fn sample_request() -> ModelRequest {
    ModelRequest {
        model: "claude-sonnet-5-5".into(),
        turns: vec![ModelTurn {
            role: Role::User,
            text: "q".into(),
        }],
        docs: vec![],
        statutes_on: true,
        cases_on: false,
    }
}

/// The `search_ph_laws` call in [`sample_script`].
#[must_use]
pub fn sample_call() -> ToolInput {
    ToolInput::SearchLaws(RawSearchInput {
        query: Some("battered woman syndrome".into()),
        law_number: Some("RA 9262".into()),
        ..RawSearchInput::default()
    })
}

/// The script every model in the contract must play back: text, a tool call, more text.
#[must_use]
pub fn sample_script() -> Script {
    Script {
        steps: vec![
            Step::Text("The Court ".into()),
            Step::Call(sample_call()),
            Step::Text("ruled [[S1]].".into()),
        ],
        end: Ok(AnswerEnd {
            usage: Usage {
                input: 26,
                output: 160,
                cache_read: 0,
                cache_write: 10_214,
            },
            stop_reason: Some("end_turn".into()),
        }),
    }
}

/// Records what the model did and answers every call with one passage.
#[derive(Debug, Default)]
pub struct RecordingHandler {
    /// Text and calls, in order.
    pub seen: Vec<Step>,
}

impl AnswerHandler for RecordingHandler {
    fn text(&mut self, piece: &str) {
        if let Some(Step::Text(last)) = self.seen.last_mut() {
            last.push_str(piece);
        } else {
            self.seen.push(Step::Text(piece.to_owned()));
        }
    }

    fn call(&mut self, input: &ToolInput) -> ToolAnswer {
        self.seen.push(Step::Call(input.clone()));
        ToolAnswer::Passages(vec![Passage {
            id: "S1".into(),
            title: "RA 9262 \u{b7} Sec. 26".into(),
            text: "SECTION 26.".into(),
        }])
    }
}

/// Runs every `AnswerModel` promise. `make` builds a model that plays the given script for any
/// request (the real adapter: a stand-in `claude` that prints it).
pub fn answer_model_contract<M: AnswerModel>(make: impl Fn(&Script) -> M) {
    plays_the_answer_in_order(&make);
    passes_a_typed_failure_on(&make);
    refuses_when_already_cancelled(&make);
}

fn plays_the_answer_in_order<M: AnswerModel>(make: &impl Fn(&Script) -> M) {
    let script = sample_script();
    let mut handler = RecordingHandler::default();

    let end = make(&script).stream(&sample_request(), &mut handler, &NeverCancelled);

    // An adapter may add a paragraph break between the text before and after a tool call.
    let seen: Vec<Step> = handler.seen.into_iter().map(trimmed).collect();
    assert_eq!(
        seen,
        script.steps.into_iter().map(trimmed).collect::<Vec<_>>()
    );
    assert_eq!(end, script.end);
}

fn trimmed(step: Step) -> Step {
    match step {
        Step::Text(text) => Step::Text(text.trim().to_owned()),
        call @ Step::Call(_) => call,
    }
}

fn passes_a_typed_failure_on<M: AnswerModel>(make: &impl Fn(&Script) -> M) {
    let script = Script {
        steps: vec![Step::Text("Part".into())],
        end: Err(AppError::new(ErrorCode::UpstreamUnavailable, "failed")),
    };
    let mut handler = RecordingHandler::default();

    let end = make(&script).stream(&sample_request(), &mut handler, &NeverCancelled);

    assert_code(end, ErrorCode::UpstreamUnavailable);
    assert_eq!(handler.seen, script.steps);
}

fn refuses_when_already_cancelled<M: AnswerModel>(make: &impl Fn(&Script) -> M) {
    let cancel = CancelFlag::default();
    cancel.cancel();
    let mut handler = RecordingHandler::default();

    let end = make(&sample_script()).stream(&sample_request(), &mut handler, &cancel);

    assert_code(end, ErrorCode::UpstreamUnavailable);
    assert_eq!(handler.seen, vec![]);
}

/// What the follow-up model replies in one contract case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowUpReply {
    /// A valid structured reply with these questions.
    Valid(Vec<String>),
    /// A reply that is not the schema's JSON.
    Garbled,
    /// The call fails.
    Failed,
}

/// Runs every `FollowUpSuggester` promise. `make` builds a suggester whose model replies `reply`.
///
/// # Panics
/// On the first broken promise.
pub fn follow_up_suggester_contract<F: FollowUpSuggester>(make: impl Fn(FollowUpReply) -> F) {
    let questions = vec!["What is BWS?".to_owned(), "Is it a defense?".to_owned()];

    let valid = make(FollowUpReply::Valid(questions.clone())).suggest("q", "a");
    let garbled = make(FollowUpReply::Garbled).suggest("q", "a");
    let failed = make(FollowUpReply::Failed).suggest("q", "a");

    assert_eq!(valid.questions, questions);
    assert!(valid.usage.is_some());
    assert_eq!(garbled.questions, Vec::<String>::new());
    assert_eq!(failed.questions, Vec::<String>::new());
}
