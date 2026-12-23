//! `FollowUpSuggester`: one short Haiku call with JSON-schema output. Model output is untrusted
//! (stack/ai-features.md): it is used only when it is exactly `{"followUps": [...]}` with at most
//! 5 strings of 1–120 UTF-16 units after trimming. Any failure gives no questions, never an error.

use crate::ClaudeCode;
use crate::command::model_args;
use crate::prompt::follow_up_prompt;
use crate::stream::finished;
use lexph_contracts::model_config::{FOLLOW_UP_MODEL, FOLLOW_UP_PROMPT, FOLLOW_UP_SCHEMA};
use lexph_core::domain::model_request::FollowUps;
use lexph_core::limits::{MAX_FOLLOW_UP, MAX_FOLLOW_UPS};
use lexph_core::ports::FollowUpSuggester;
use lexph_core::util::text::utf16_len;
use serde_json::Value;

const ARGS: [&str; 8] = [
    "--system-prompt",
    FOLLOW_UP_PROMPT,
    "--output-format",
    "json",
    "--json-schema",
    FOLLOW_UP_SCHEMA,
    "--model",
    FOLLOW_UP_MODEL,
];

impl FollowUpSuggester for ClaudeCode {
    fn suggest(&self, question: &str, answer_excerpt: &str) -> FollowUps {
        let prompt = follow_up_prompt(question, answer_excerpt);
        let timeout = self.config.follow_up_timeout;
        let Ok(printed) = self.output_of(&model_args(&ARGS), prompt, timeout) else {
            self.log.warn("follow_ups.none", "call_failed");
            return FollowUps::default();
        };
        let reply = finished(&serde_json::from_str(&printed).unwrap_or(Value::Null));
        let questions = reply.result.as_deref().and_then(questions_of);
        let trusted = questions.filter(|_| !reply.failed);
        if trusted.is_none() {
            self.log.warn("follow_ups.none", "invalid_output");
        }
        FollowUps {
            questions: trusted.unwrap_or_default(),
            usage: Some(reply.usage),
        }
    }
}

/// The validated questions, or `None` when the reply is not trusted.
fn questions_of(reply: &str) -> Option<Vec<String>> {
    let parsed: Value = serde_json::from_str(reply).ok()?;
    let object = parsed.as_object().filter(|o| o.len() == 1)?;
    let items = object.get("followUps")?.as_array()?;
    if items.len() > MAX_FOLLOW_UPS {
        return None;
    }
    items.iter().map(valid_question).collect()
}

fn valid_question(item: &Value) -> Option<String> {
    let trimmed = item.as_str()?.trim();
    (1..=MAX_FOLLOW_UP)
        .contains(&utf16_len(trimmed))
        .then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::questions_of;

    #[test]
    fn trusts_only_the_exact_shape_within_its_bounds() {
        let ok = questions_of(r#"{"followUps":["  Why? ","What next?"]}"#);
        assert_eq!(ok, Some(vec!["Why?".to_owned(), "What next?".to_owned()]));

        let long = format!(r#"{{"followUps":["{}"]}}"#, "x".repeat(121));
        let refused = [
            r#"{"followUps":[""]}"#,
            r#"{"followUps":["a","b","c","d","e","f"]}"#,
            r#"{"followUps":[1]}"#,
            r#"{"followUps":["a"],"more":1}"#,
            r#"["a"]"#,
            "Here are some questions",
            &long,
        ];
        for reply in refused {
            assert_eq!(questions_of(reply), None, "{reply}");
        }
    }
}
