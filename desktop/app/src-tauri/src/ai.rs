//! The Claude-facing ports the composition binds: the answer model, the follow-up suggester, the
//! connection check and the PDF text reader. Production builds the first three on the user's own
//! Claude Code (Phase 10: there is no API key); tests inject fakes.

use lexph_adapters::log::StderrLogger;
use lexph_adapters::system::SystemClock;
use lexph_claude_code::{ClaudeCode, ClaudeCodeConfig};
use lexph_core::error::{AppError, AppResult, ErrorCode};
use lexph_core::ports::{AnswerModel, ClaudeConnection, FollowUpSuggester, Logger, PdfTextReader};
use lexph_pdf::LopdfTextReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Longest answer, tool calls included.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(300);
/// Longest follow-up call; the answer is already on screen then.
const FOLLOW_UP_TIMEOUT: Duration = Duration::from_secs(15);
/// Longest connection check.
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

/// Where Claude Code's installers put `claude` under the home folder.
const HOME_PROGRAMS: [&str; 2] = [".local/bin/claude", ".claude/local/claude"];
/// Where Homebrew and npm put it.
const SYSTEM_PROGRAMS: [&str; 2] = ["/opt/homebrew/bin/claude", "/usr/local/bin/claude"];

/// The bound AI and processing ports.
pub struct AiPorts {
    /// Streams answers.
    pub model: Arc<dyn AnswerModel>,
    /// Suggests follow-ups.
    pub follow_ups: Arc<dyn FollowUpSuggester>,
    /// Whether the user's Claude Code can answer.
    pub connection: Arc<dyn ClaudeConnection>,
    /// Reads the text of a PDF.
    pub reader: Box<dyn PdfTextReader>,
    /// Warnings about best-effort steps and background failures.
    pub log: Arc<dyn Logger>,
}

impl AiPorts {
    /// The production ports on the Claude Code that `config` describes.
    #[must_use]
    pub fn claude_code(config: ClaudeCodeConfig) -> Self {
        let log: Arc<dyn Logger> = Arc::new(StderrLogger);
        let code = ClaudeCode::new(config, Box::new(SystemClock), Arc::clone(&log));
        let code = Arc::new(code);
        Self {
            model: code.clone(),
            follow_ups: code.clone(),
            connection: code,
            reader: Box::new(LopdfTextReader),
            log,
        }
    }
}

/// The places `claude` may be, best first.
fn programs(home: Option<&Path>) -> Vec<PathBuf> {
    let in_home = home
        .into_iter()
        .flat_map(|h| HOME_PROGRAMS.map(|p| h.join(p)));
    in_home.chain(SYSTEM_PROGRAMS.map(PathBuf::from)).collect()
}

/// The configuration of this Mac: its environment, this program as the tool shim, and the user's
/// private temporary folder.
///
/// # Errors
/// `INTERNAL` when this program's own path is unknown.
pub fn claude_code_config() -> AppResult<ClaudeCodeConfig> {
    let shim = std::env::current_exe()
        .map_err(|e| AppError::new(ErrorCode::Internal, format!("own path: {}", e.kind())))?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    Ok(ClaudeCodeConfig {
        candidates: programs(home.as_deref()),
        env: std::env::vars_os().collect(),
        shim,
        temp_dir: std::env::temp_dir(),
        answer_timeout: ANSWER_TIMEOUT,
        follow_up_timeout: FOLLOW_UP_TIMEOUT,
        check_timeout: CHECK_TIMEOUT,
    })
}
