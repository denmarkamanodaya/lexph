//! Fakes of the ask-flow ports: a scripted answer model, fixed follow-ups and a cancel flag.

use lexph_core::domain::model_request::{
    AnswerEnd, FollowUps, ModelRequest, ToolAnswer, ToolInput,
};
use lexph_core::error::{AppError, AppResult, ErrorCode};
use lexph_core::ports::{AnswerHandler, AnswerModel, CancelSignal, FollowUpSuggester};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

/// One thing a scripted model does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Streams this text.
    Text(String),
    /// Makes this tool call.
    Call(ToolInput),
}

/// What a scripted model does, then how it ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    /// Steps, in order.
    pub steps: Vec<Step>,
    /// The result after the last step.
    pub end: AppResult<AnswerEnd>,
}

/// Plays one [`Script`] for every request, checking the cancel signal before every step, and
/// records the requests and what each tool call returned.
#[derive(Debug)]
pub struct ScriptedModel {
    script: Script,
    requests: Mutex<Vec<ModelRequest>>,
    answers: Mutex<Vec<ToolAnswer>>,
}

fn copied<T: Clone>(items: &Mutex<Vec<T>>) -> Vec<T> {
    items.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn record<T>(items: &Mutex<Vec<T>>, item: T) {
    items
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(item);
}

impl ScriptedModel {
    /// A model that plays `script` for every request.
    #[must_use]
    pub fn new(script: Script) -> Self {
        Self {
            script,
            requests: Mutex::new(vec![]),
            answers: Mutex::new(vec![]),
        }
    }

    /// The requests received so far.
    #[must_use]
    pub fn requests(&self) -> Vec<ModelRequest> {
        copied(&self.requests)
    }

    /// What every tool call returned so far.
    #[must_use]
    pub fn answers(&self) -> Vec<ToolAnswer> {
        copied(&self.answers)
    }
}

fn unless_cancelled(cancel: &dyn CancelSignal) -> AppResult<()> {
    if cancel.is_cancelled() {
        return Err(AppError::new(
            ErrorCode::UpstreamUnavailable,
            "the answer was cancelled",
        ));
    }
    Ok(())
}

impl AnswerModel for ScriptedModel {
    fn stream(
        &self,
        request: &ModelRequest,
        handler: &mut dyn AnswerHandler,
        cancel: &dyn CancelSignal,
    ) -> AppResult<AnswerEnd> {
        record(&self.requests, request.clone());
        for step in &self.script.steps {
            unless_cancelled(cancel)?;
            match step {
                Step::Text(text) => handler.text(text),
                Step::Call(input) => record(&self.answers, handler.call(input)),
            }
        }
        unless_cancelled(cancel)?;
        self.script.end.clone()
    }
}

/// Returns fixed follow-ups and records each `(question, excerpt)`.
#[derive(Debug, Default)]
pub struct FixedFollowUps {
    answer: FollowUps,
    asked: Mutex<Vec<(String, String)>>,
}

impl FixedFollowUps {
    /// A suggester that always returns `answer`.
    #[must_use]
    pub fn returning(answer: FollowUps) -> Self {
        Self {
            answer,
            asked: Mutex::new(vec![]),
        }
    }

    /// Every `(question, answer excerpt)` asked so far.
    #[must_use]
    pub fn asked(&self) -> Vec<(String, String)> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl FollowUpSuggester for FixedFollowUps {
    fn suggest(&self, question: &str, answer_excerpt: &str) -> FollowUps {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push((question.to_owned(), answer_excerpt.to_owned()));
        self.answer.clone()
    }
}

/// A cancel flag a test (or a sink) can set.
#[derive(Debug, Default)]
pub struct CancelFlag(AtomicBool);

impl CancelFlag {
    /// Sets the flag.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl CancelSignal for CancelFlag {
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
