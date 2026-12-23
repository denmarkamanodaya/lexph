//! Builds and runs the `claude` child process: an argument array (never a shell), an allowlisted
//! environment, the prompt on stdin, and a kill when the caller is done with it.

use crate::run_dir::RunDir;
use crate::{ClaudeCode, local, unavailable};
use lexph_core::error::{AppError, AppResult, ErrorCode};
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// The only variables the child gets from this process. No `ANTHROPIC_*`, Bedrock, Vertex or
/// `CLAUDE_*` variable can pass, so an API key in the user's environment is never used.
const ALLOWED_ENV: [&str; 6] = ["HOME", "USER", "LOGNAME", "TMPDIR", "LANG", "LC_ALL"];

/// Where a Claude Code installed as a script finds its own runtime.
const PATH_TAIL: &str = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";

/// Tokens one tool result may have before Claude Code cuts it (core bounds results in characters:
/// `limits::DOC_RESULT_CHARS`).
const TOOL_OUTPUT_TOKENS: (&str, &str) = ("MAX_MCP_OUTPUT_TOKENS", "50000");

/// The flags every model call has. `--restricted` keeps the user's own hooks, plugins and
/// instructions out; `--tools ""` removes the built-in tools (files, shell, web). `--bare` is
/// never used: it turns subscription sign-in off.
const BASE_ARGS: [&str; 7] = [
    "-p",
    "--restricted",
    "--strict-mcp-config",
    "--no-session-persistence",
    "--disable-slash-commands",
    "--tools",
    "",
];

fn child_env(env: &[(OsString, OsString)], program: &Path) -> Vec<(OsString, OsString)> {
    let mut path = program.parent().map(OsString::from).unwrap_or_default();
    path.push(":");
    path.push(PATH_TAIL);
    let allowed = |name: &OsStr| ALLOWED_ENV.iter().any(|a| name == *a);
    let kept = env.iter().filter(|(name, _)| allowed(name)).cloned();
    let (limit, tokens) = TOOL_OUTPUT_TOKENS;
    kept.chain([("PATH".into(), path), (limit.into(), tokens.into())])
        .collect()
}

/// A running child; dropping it kills and reaps the process.
pub(crate) struct Running(Child);

impl Running {
    /// The child's output (once).
    pub(crate) fn output(&mut self) -> AppResult<ChildStdout> {
        let taken = self.0.stdout.take();
        taken.ok_or_else(|| unavailable("Claude Code has no output"))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Recovery: both fail only when the process has already ended, which is the goal.
        let _killed = self.0.kill();
        let _reaped = self.0.wait();
    }
}

impl ClaudeCode {
    /// A fresh private folder for one run.
    pub(crate) fn run_dir(&self) -> AppResult<RunDir> {
        RunDir::create(&self.config.temp_dir, self.clock.now_ms())
    }

    /// Starts `claude` with exactly `args`, `input` on stdin, in the run's empty folder.
    ///
    /// # Errors
    /// `CLAUDE_NOT_INSTALLED` when there is none; `INTERNAL` when it cannot start.
    pub(crate) fn start(&self, dir: &RunDir, args: &[&str], input: String) -> AppResult<Running> {
        let program = self.program().ok_or_else(|| {
            AppError::new(
                ErrorCode::ClaudeNotInstalled,
                "Claude Code is not installed",
            )
        })?;
        let mut child = Command::new(program)
            .args(args)
            .env_clear()
            .envs(child_env(&self.config.env, program))
            .current_dir(dir.work_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| local("start Claude Code", &e))?;
        if let Some(mut stdin) = child.stdin.take() {
            // Its own thread: a long prompt fills the pipe before the child reads it. A child that
            // ends early closes the pipe; the caller then sees its output end.
            std::thread::spawn(move || stdin.write_all(input.as_bytes()));
        }
        Ok(Running(child))
    }

    /// Runs `claude` with `args` and returns everything it printed, whatever its exit code.
    ///
    /// # Errors
    /// Those of [`Self::start`]; `UPSTREAM_UNAVAILABLE` when `timeout` passes first.
    pub(crate) fn output_of(
        &self,
        args: &[&str],
        input: String,
        timeout: Duration,
    ) -> AppResult<String> {
        let dir = self.run_dir()?;
        let mut child = self.start(&dir, args, input)?;
        let mut stdout = child.output()?;
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let mut text = String::new();
            let read = stdout.read_to_string(&mut text).map(|_| text);
            send.send(read)
        });
        receive
            .recv_timeout(timeout)
            .map_err(|_| unavailable("Claude Code took too long"))?
            .map_err(|e| local("read Claude Code", &e))
    }
}

/// [`BASE_ARGS`] followed by `more`.
pub(crate) fn model_args<'a>(more: &[&'a str]) -> Vec<&'a str> {
    BASE_ARGS.iter().chain(more).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::child_env;
    use std::path::Path;

    #[test]
    fn no_key_or_provider_variable_reaches_the_child() {
        let env = [
            "HOME",
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "AWS_PROFILE",
            "PATH",
        ];
        let env: Vec<_> = env.iter().map(|n| ((*n).into(), "x".into())).collect();

        let child = child_env(&env, Path::new("/Users/a/.local/bin/claude"));

        let names: Vec<_> = child.iter().map(|(n, _)| n.to_str().unwrap()).collect();
        assert_eq!(names, ["HOME", "PATH", "MAX_MCP_OUTPUT_TOKENS"]);
        let path = child[1].1.to_str().unwrap();
        assert!(path.starts_with("/Users/a/.local/bin:/opt/homebrew/bin:"));
    }
}
