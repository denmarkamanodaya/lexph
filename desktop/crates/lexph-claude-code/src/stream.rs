//! Reads one line of `claude --output-format stream-json`. Pure; unknown lines are ignored, so a
//! newer Claude Code that adds event types keeps working.

use lexph_core::model::Usage;
use serde_json::Value;

/// What a line means for the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StreamLine {
    /// The run started; `uses_key` is true unless it reports that no API key is used.
    Started { uses_key: bool },
    /// A new assistant message begins (after tool results, for example).
    Message,
    /// A piece of answer text.
    Text(String),
    /// The plan refused the request; usage returns at this epoch second, when known.
    PlanLimit { resets_at: Option<i64> },
    /// The run ended.
    Finished(Finished),
    /// Nothing the answer needs.
    Other,
}

/// The `result` line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Finished {
    pub(crate) failed: bool,
    /// HTTP status of the failed model call, when there was one.
    pub(crate) http_status: Option<i64>,
    pub(crate) stop_reason: Option<String>,
    pub(crate) usage: Usage,
    /// The final text (the JSON of a structured reply).
    pub(crate) result: Option<String>,
}

fn usage_of(usage: &Value) -> Usage {
    let count = |key: &str| usage[key].as_u64().unwrap_or(0);
    Usage {
        input: count("input_tokens"),
        output: count("output_tokens"),
        cache_read: count("cache_read_input_tokens"),
        cache_write: count("cache_creation_input_tokens"),
    }
}

/// The `result` object of a finished run. A missing `is_error` counts as a failure.
pub(crate) fn finished(line: &Value) -> Finished {
    let text = |key: &str| line[key].as_str().map(str::to_owned);
    Finished {
        failed: line["is_error"].as_bool().unwrap_or(true),
        http_status: line["api_error_status"].as_i64(),
        stop_reason: text("stop_reason"),
        usage: usage_of(&line["usage"]),
        result: text("result"),
    }
}

fn model_event(event: &Value) -> StreamLine {
    match event["type"].as_str() {
        Some("message_start") => StreamLine::Message,
        Some("content_block_delta") if event["delta"]["type"] == "text_delta" => {
            StreamLine::Text(event["delta"]["text"].as_str().unwrap_or_default().into())
        }
        _ => StreamLine::Other,
    }
}

/// Reads one line; one that is not JSON is `Other`.
pub(crate) fn read_line(line: &str) -> StreamLine {
    let Ok(line) = serde_json::from_str::<Value>(line) else {
        return StreamLine::Other;
    };
    match line["type"].as_str() {
        Some("system") if line["subtype"] == "init" => StreamLine::Started {
            uses_key: line["apiKeySource"] != "none",
        },
        // Only the main conversation's text is the answer.
        Some("stream_event") if line["parent_tool_use_id"].is_null() => model_event(&line["event"]),
        Some("rate_limit_event") if line["rate_limit_info"]["status"] == "rejected" => {
            StreamLine::PlanLimit {
                resets_at: line["rate_limit_info"]["resetsAt"].as_i64(),
            }
        }
        Some("result") => StreamLine::Finished(finished(&line)),
        _ => StreamLine::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::{StreamLine, read_line};

    #[test]
    fn a_run_that_does_not_say_it_uses_no_key_counts_as_using_one() {
        let line = |source: &str| format!(r#"{{"type":"system","subtype":"init"{source}}}"#);

        let read = |source: &str| read_line(&line(source));

        let started = |uses_key| StreamLine::Started { uses_key };
        assert_eq!(read(r#","apiKeySource":"none""#), started(false));
        assert_eq!(
            read(r#","apiKeySource":"ANTHROPIC_API_KEY""#),
            started(true)
        );
        assert_eq!(read(""), started(true));
    }

    #[test]
    fn only_a_rejected_limit_stops_the_answer() {
        let line = |status: &str| {
            format!(
                r#"{{"type":"rate_limit_event","rate_limit_info":{{"status":"{status}","resetsAt":1798015800}}}}"#
            )
        };

        assert_eq!(read_line(&line("allowed")), StreamLine::Other);
        assert_eq!(
            read_line(&line("rejected")),
            StreamLine::PlanLimit {
                resets_at: Some(1_798_015_800)
            }
        );
    }

    #[test]
    fn unknown_and_broken_lines_are_ignored() {
        for line in ["", "not json", "{}", r#"{"type":"new_event"}"#] {
            assert_eq!(read_line(line), StreamLine::Other);
        }
    }
}
