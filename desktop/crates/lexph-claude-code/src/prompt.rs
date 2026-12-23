//! The text Claude Code reads on stdin: the earlier conversation, the names of the attached
//! documents, then the question.

use lexph_core::domain::doc_tools::document_label;
use lexph_core::domain::model_request::{AttachedDoc, ModelRequest, ModelTurn};
use lexph_core::model::Role;

fn earlier_turns(turns: &[ModelTurn]) -> String {
    let turn = |t: &ModelTurn| {
        let role = match t.role {
            Role::User => "user",
            Role::Assistant => "assistant",
        };
        format!("<{role}>\n{}\n</{role}>", t.text)
    };
    let all: Vec<_> = turns.iter().map(turn).collect();
    format!(
        "<earlier_conversation>\n{}\n</earlier_conversation>\n\n",
        all.join("\n")
    )
}

fn attached(docs: &[AttachedDoc]) -> String {
    let line = |(i, d): (usize, &AttachedDoc)| {
        let (first, last) = (d.pages.start_page, d.pages.end_page);
        format!(
            "{}: {} (pages {first} to {last})",
            document_label(i),
            d.title
        )
    };
    let all: Vec<_> = docs.iter().enumerate().map(line).collect();
    format!(
        "<attached_documents>\n{}\n</attached_documents>\n\n",
        all.join("\n")
    )
}

/// The stdin text for `request`; the last turn is the question.
pub(crate) fn user_prompt(request: &ModelRequest) -> String {
    let mut prompt = String::new();
    let Some((question, earlier)) = request.turns.split_last() else {
        return prompt;
    };
    if !earlier.is_empty() {
        prompt.push_str(&earlier_turns(earlier));
    }
    if !request.docs.is_empty() {
        prompt.push_str(&attached(&request.docs));
    }
    prompt.push_str(&question.text);
    prompt
}

/// The stdin text of the follow-up call.
pub(crate) fn follow_up_prompt(question: &str, answer_excerpt: &str) -> String {
    format!(
        "<question>\n{question}\n</question>\n<answer_start>\n{answer_excerpt}\n</answer_start>"
    )
}
