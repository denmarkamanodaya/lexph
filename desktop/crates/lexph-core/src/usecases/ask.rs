//! The ask use case (docs/desktop/phases/phase-10-claude-subscription.md; first built in phase-2 §3).
//! Order: model allowlist, chat, attachments (before the meter, so a refused document is not
//! counted), the Claude connection, the daily meter (one conditional write BEFORE the model call),
//! history; then the user message (and the auto-title), the stream with its tool calls,
//! follow-ups, and ALWAYS the assistant message (with a note when the answer failed or was cut
//! off); then usage.

use crate::domain::model_request::{AnswerEnd, ModelRequest};
use crate::domain::model_turns::build_model_turns;
use crate::error::{AppError, AppResult, ErrorCode};
use crate::limits::{FOLLOW_UP_ANSWER_CHARS, MAX_MESSAGE_TEXT};
use crate::model::{Citation, Message, Usage};
use crate::ports::{
    AnswerModel, AnswerSink, CancelSignal, CaseSearch, ChatStore, ClaudeConnection, Clock,
    DocStore, FollowUpSuggester, IdGenerator, LawSearch, PageStore, UsageMeter,
};
use crate::usecases::chat_turn::{self, TurnDeps};
use crate::util::text::truncate_utf16;
use crate::util::time::{seconds_until_next_utc_day, utc_day};

mod attach;
mod draft;
mod store;
mod tools;

pub use store::{CUT_OFF_NOTE, FAILED_NOTE};

/// Model settings the composition root passes in.
#[derive(Debug, Clone, Copy)]
pub struct AskConfig<'a> {
    /// Allowed model ids, first = default.
    pub model_ids: &'a [&'a str],
    /// Most past messages sent.
    pub max_history_turns: usize,
    /// Questions per UTC day.
    pub daily_question_cap: u32,
}

/// What the ask use case needs.
pub struct AskDeps<'a> {
    /// Chats and messages.
    pub chats: &'a dyn ChatStore,
    /// Documents.
    pub docs: &'a dyn DocStore,
    /// The text of the documents' pages.
    pub pages: &'a dyn PageStore,
    /// The user's Claude Code; asking is refused unless it is ready.
    pub connection: &'a dyn ClaudeConnection,
    /// The answer model.
    pub model: &'a dyn AnswerModel,
    /// The follow-up suggester.
    pub follow_ups: &'a dyn FollowUpSuggester,
    /// The PH law index; `None` when the build has none (no statute tools then).
    pub law: Option<&'a dyn LawSearch>,
    /// The Supreme Court decisions index; `None` when the build has none (no case tools then).
    pub cases: Option<&'a dyn CaseSearch>,
    /// The daily meter and token counters.
    pub meter: &'a dyn UsageMeter,
    /// Ids.
    pub ids: &'a dyn IdGenerator,
    /// Time.
    pub clock: &'a dyn Clock,
    /// Model settings.
    pub config: AskConfig<'a>,
}

impl AskDeps<'_> {
    /// The ports that storing the question needs.
    fn turn(&self) -> TurnDeps<'_> {
        TurnDeps {
            chats: self.chats,
            ids: self.ids,
            clock: self.clock,
        }
    }
}

/// One question: the chat, its text and the model the client chose (`None` = the default).
#[derive(Debug, Clone, Copy)]
pub struct Question<'q> {
    /// The chat id, already format-checked.
    pub chat_id: &'q str,
    /// The question, already length-checked.
    pub text: &'q str,
    /// Requested model id.
    pub model: Option<&'q str>,
}

/// The stored answer and the call's token usage (the `done` event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskOutcome {
    /// The stored assistant message.
    pub message: Message,
    /// Usage of the answer call.
    pub usage: Usage,
}

/// The answer as it streamed, and how it ended.
struct Answer {
    text: String,
    citations: Vec<Citation>,
    end: AppResult<AnswerEnd>,
    model: String,
}

/// The requested model if allowed, the default when none was asked for; else `VALIDATION_FAILED`.
fn choose_model(allowed: &[&str], requested: Option<&str>) -> AppResult<String> {
    let chosen = match requested {
        None => allowed.first().copied(),
        Some(id) => allowed.iter().copied().find(|a| *a == id),
    };
    chosen
        .map(str::to_owned)
        .ok_or_else(|| AppError::new(ErrorCode::ValidationFailed, "this model is not available"))
}

/// Admits the question: refuses it without a ready Claude Code (before the meter, so not counted),
/// then counts it for today, before any model call.
fn admit(deps: &AskDeps<'_>, now_ms: i64) -> AppResult<()> {
    deps.connection.status().require_ready()?;
    let admitted = deps
        .meter
        .admit_question(&utc_day(now_ms), deps.config.daily_question_cap);
    admitted.map_err(|e| match e.code {
        ErrorCode::DailyCapReached => AppError::new(e.code, "daily question limit reached")
            .with_retry_after(seconds_until_next_utc_day(now_ms)),
        _ => e,
    })
}

/// Answers one question in a chat, streaming into `sink`.
///
/// # Errors
/// Before `sink.open()`, in this order: `VALIDATION_FAILED` (model not allowed), `CHAT_NOT_FOUND`,
/// `DOC_NOT_FOUND` (an attachment is missing, not ready or not read; not counted against the
/// cap), `CLAUDE_NOT_INSTALLED`, `CLAUDE_NOT_SIGNED_IN` or `CLAUDE_KEY_LOGIN` (not counted),
/// `DAILY_CAP_REACHED` (with the seconds to the next UTC day) or a store failure. After it:
/// `PLAN_LIMIT_REACHED` or `UPSTREAM_UNAVAILABLE` (the call failed or was cancelled; both messages are stored, the answer with `FAILED_NOTE` and
/// `stopReason: "error"`) or a store failure.
pub fn ask(
    deps: &AskDeps<'_>,
    question: Question<'_>,
    sink: &mut dyn AnswerSink,
    cancel: &dyn CancelSignal,
) -> AppResult<AskOutcome> {
    let started_ms = deps.clock.now_ms();
    let chat_id = question.chat_id;
    let model = choose_model(deps.config.model_ids, question.model)?;
    let chat = deps.chats.get_chat(chat_id)?;
    // Deliberate deviation from ask-question/v1.ts (which metered first): attachments are resolved
    // BEFORE the daily meter, so a question refused with DOC_NOT_FOUND is not counted.
    let docs = attach::attached_docs((deps.docs, deps.pages), &chat.value.doc_ids)?;
    admit(deps, started_ms)?;
    // At least one message is read, so "no messages yet" is known even when no history is sent.
    let history = deps
        .chats
        .recent_messages(chat_id, deps.config.max_history_turns.max(1))?;
    chat_turn::store_question(deps.turn(), &chat, question.text, history.is_empty())?;
    let request = ModelRequest {
        model,
        turns: build_model_turns(&history, question.text, deps.config.max_history_turns),
        docs,
        statutes_on: chat.value.statutes && deps.law.is_some(),
        // One toggle for both: the chat's Statutes switch also offers the decisions.
        cases_on: chat.value.statutes && deps.cases.is_some(),
    };
    sink.open();
    let answer = draft::answer(deps, request, (&mut *sink, cancel));
    // Follow-ups only after a successful answer (a cancelled one already ended as a failure).
    let follow_ups = match &answer.end {
        Ok(_) => {
            let excerpt = truncate_utf16(&answer.text, FOLLOW_UP_ANSWER_CHARS);
            let suggested = deps.follow_ups.suggest(question.text, excerpt);
            sink.follow_ups(&suggested.questions);
            suggested
        }
        Err(_) => crate::domain::model_request::FollowUps::default(),
    };
    store::store_answer(deps, chat_id, (answer, follow_ups), started_ms)
}

/// The stored text: the streamed text plus the note, capped at 200,000 UTF-16 units.
fn final_text(text: &str, note: &str) -> String {
    truncate_utf16(&format!("{text}{note}"), MAX_MESSAGE_TEXT).to_owned()
}
