//! `ClaudeCode`: the answer model, the follow-up suggester and the connection check on the user's
//! own installed and signed-in Claude Code (docs/desktop/phases/phase-10-claude-subscription.md §1).
//!
//! `LexPH` starts the unmodified `claude` command for each question. It never sees a password, a
//! token or an API key: the child environment is built from an allowlist, only a Claude
//! subscription sign-in is accepted, and a run that reports an API key is stopped.

mod answer;
mod command;
mod connection;
mod follow_ups;
mod mcp;
mod prompt;
mod run_dir;
pub mod shim;
mod socket;
mod stream;
mod tool_call;

use lexph_core::error::{AppError, ErrorCode};
use lexph_core::ports::{Clock, Logger};
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// What the composition root decides.
pub struct ClaudeCodeConfig {
    /// Where `claude` may be installed, best first. A Mac app does not get the shell's `PATH`.
    pub candidates: Vec<PathBuf>,
    /// This process's environment; only allowlisted names reach the child.
    pub env: Vec<(OsString, OsString)>,
    /// The program that Claude Code starts for the tools; it runs [`shim::run`] when its
    /// arguments are `mcp <socket>`.
    pub shim: PathBuf,
    /// A folder only this user can read, for the per-run socket and empty working folder.
    pub temp_dir: PathBuf,
    /// Longest answer.
    pub answer_timeout: Duration,
    /// Longest follow-up call.
    pub follow_up_timeout: Duration,
    /// Longest connection check.
    pub check_timeout: Duration,
}

/// The user's Claude Code.
pub struct ClaudeCode {
    config: ClaudeCodeConfig,
    clock: Box<dyn Clock>,
    log: Arc<dyn Logger>,
}

impl ClaudeCode {
    /// Binds the adapter; nothing is started until it is used.
    #[must_use]
    pub fn new(config: ClaudeCodeConfig, clock: Box<dyn Clock>, log: Arc<dyn Logger>) -> Self {
        Self { config, clock, log }
    }

    /// The installed `claude`, if any.
    fn program(&self) -> Option<&PathBuf> {
        self.config.candidates.iter().find(|p| p.is_file())
    }
}

/// `UPSTREAM_UNAVAILABLE` with what failed (never a prompt or an answer).
fn unavailable(what: &str) -> AppError {
    AppError::new(ErrorCode::UpstreamUnavailable, what)
}

/// `INTERNAL` for a local file, socket or process failure.
fn local(what: &str, e: &std::io::Error) -> AppError {
    AppError::new(ErrorCode::Internal, format!("{what}: {}", e.kind()))
}
