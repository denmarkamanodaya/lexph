//! Builds the model turns for one question (docs/contract.md "Model call"): the last N stored
//! messages from the first user message on, same-role neighbours merged, `"(no answer)"` for empty
//! text, then the new question.

use crate::domain::model_request::ModelTurn;
use crate::model::{Message, Role};

/// Text sent for a stored message whose text is empty (as the original server did).
pub const EMPTY_TEXT: &str = "(no answer)";

/// Joins consecutive turns of the same role, so roles always alternate.
fn alternate(turns: impl Iterator<Item = (Role, String)>) -> Vec<(Role, String)> {
    let mut out: Vec<(Role, String)> = Vec::new();
    for (role, text) in turns {
        match out.last_mut() {
            Some((last_role, last_text)) if *last_role == role => {
                last_text.push_str("\n\n");
                last_text.push_str(&text);
            }
            _ => out.push((role, text)),
        }
    }
    out
}

/// The turns for one question.
///
/// `history` is the chat's stored messages, oldest first, before the question; at most
/// `max_history_turns` past messages are sent. The result alternates roles and starts and ends with a user turn.
#[must_use]
pub fn build_model_turns(
    history: &[Message],
    question: &str,
    max_history_turns: usize,
) -> Vec<ModelTurn> {
    let window = &history[history.len().saturating_sub(max_history_turns)..];
    let past = window.iter().skip_while(|m| m.role != Role::User).map(|m| {
        let text = if m.text.is_empty() {
            EMPTY_TEXT
        } else {
            &m.text
        };
        (m.role, text.to_owned())
    });
    alternate(past.chain(std::iter::once((Role::User, question.to_owned()))))
        .into_iter()
        .map(|(role, text)| ModelTurn { role, text })
        .collect()
}
