//! A stand-in for the `claude` program: a small script that prints a planned stream, makes the
//! planned tool calls through the configured MCP server, and records how it was started. Tests of
//! the real adapter and of the app use it, so no test needs a Claude account.

use crate::fakes::{Script, Step};
use lexph_core::domain::model_request::{RawSearchInput, ToolInput};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const PROGRAM: &str = include_str!("claude.py");

/// The printed `claude auth status` of a subscription sign-in.
#[must_use]
pub fn signed_in() -> Value {
    json!({ "loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty" })
}

/// The installed stand-in.
#[derive(Debug, Clone)]
pub struct StandIn {
    dir: PathBuf,
}

/// The tool name and arguments of a statute search (the only call the shared scripts make).
fn call_of(input: &ToolInput) -> Value {
    match input {
        ToolInput::SearchLaws(RawSearchInput {
            query, law_number, ..
        }) => json!({
            "name": "search_ph_laws",
            "arguments": { "query": query, "law_number": law_number }
        }),
        other => panic!("the stand-in cannot make {other:?}"),
    }
}

fn step_of(step: &Step) -> Value {
    match step {
        Step::Text(text) => json!({ "text": text }),
        Step::Call(input) => json!({ "call": call_of(input) }),
    }
}

/// The `result` line of `script`: a failure when it ends in an error.
fn result_of(script: &Script) -> Value {
    match &script.end {
        Ok(end) => json!({
            "type": "result",
            "is_error": false,
            "stop_reason": end.stop_reason,
            "usage": {
                "input_tokens": end.usage.input,
                "output_tokens": end.usage.output,
                "cache_read_input_tokens": end.usage.cache_read,
                "cache_creation_input_tokens": end.usage.cache_write
            }
        }),
        Err(_) => json!({ "type": "result", "is_error": true }),
    }
}

impl StandIn {
    /// Installs it as `<dir>/claude`, signed in, with an empty answer.
    ///
    /// # Panics
    /// When `dir` cannot be written (a test-setup failure).
    #[must_use]
    pub fn install(dir: &Path) -> Self {
        let program = dir.join("claude");
        std::fs::write(&program, PROGRAM).unwrap();
        let runnable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&program, runnable).unwrap();
        let installed = Self { dir: dir.into() };
        installed.set("auth", &signed_in());
        installed.set("lines", &json!([]));
        installed
    }

    /// Its path.
    #[must_use]
    pub fn program(&self) -> PathBuf {
        self.dir.join("claude")
    }

    fn set(&self, name: &str, value: &Value) {
        std::fs::write(self.dir.join(name), value.to_string()).unwrap();
    }

    /// Sets what `claude auth status` prints.
    pub fn auth(&self, status: &Value) {
        self.set("auth", status);
    }

    /// Plays `script` for every answer, after a start line that reports no API key.
    pub fn play(&self, script: &Script) {
        let mut steps = vec![json!({ "line": {
            "type": "system", "subtype": "init", "apiKeySource": "none"
        } })];
        steps.extend(script.steps.iter().map(step_of));
        steps.push(json!({ "line": result_of(script) }));
        self.play_steps(&steps);
    }

    /// Plays raw steps: `{"line": <printed JSON>}`, `{"text": ..}`, `{"call": {name, arguments}}`
    /// or `{"sleep": <seconds>}`.
    pub fn play_steps(&self, steps: &[Value]) {
        self.set("lines", &Value::Array(steps.to_vec()));
    }

    /// What it recorded under `name`: `started` (`argv`, `env`, `cwd`, `pid`, `stdin`) of the last
    /// answer, or `replies` (every MCP reply).
    ///
    /// # Panics
    /// When nothing was recorded.
    #[must_use]
    pub fn recorded(&self, name: &str) -> Value {
        let text = std::fs::read_to_string(self.dir.join(name)).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    /// Whether `name` was recorded.
    #[must_use]
    pub fn has_recorded(&self, name: &str) -> bool {
        self.dir.join(name).exists()
    }
}
