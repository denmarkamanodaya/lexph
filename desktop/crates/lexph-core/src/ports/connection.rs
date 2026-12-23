//! Port of the Claude connection: whether this Mac's Claude Code can answer on the user's own
//! subscription (docs/desktop/phases/phase-10-claude-subscription.md §1).

use crate::error::{AppError, AppResult, ErrorCode};

/// The state of the user's Claude Code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeStatus {
    /// Signed in with a Claude subscription: questions can be asked.
    Ready,
    /// Claude Code is not installed.
    NotInstalled,
    /// Claude Code has no signed-in account.
    NotSignedIn,
    /// Claude Code would bill an API key or a cloud account, so `LexPH` does not use it.
    KeyLogin,
    /// The state could not be read.
    Unavailable,
}

impl ClaudeStatus {
    /// The wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::NotInstalled => "not_installed",
            Self::NotSignedIn => "not_signed_in",
            Self::KeyLogin => "api_key",
            Self::Unavailable => "unavailable",
        }
    }

    /// Succeeds only for [`ClaudeStatus::Ready`]; every other state refuses the question.
    ///
    /// # Errors
    /// `CLAUDE_NOT_INSTALLED`, `CLAUDE_NOT_SIGNED_IN`, `CLAUDE_KEY_LOGIN` or
    /// `UPSTREAM_UNAVAILABLE`.
    pub fn require_ready(self) -> AppResult<()> {
        let (code, message) = match self {
            Self::Ready => return Ok(()),
            Self::NotInstalled => (
                ErrorCode::ClaudeNotInstalled,
                "Claude Code is not installed",
            ),
            Self::NotSignedIn => (
                ErrorCode::ClaudeNotSignedIn,
                "Claude Code is not signed in to a Claude account",
            ),
            Self::KeyLogin => (
                ErrorCode::ClaudeKeyLogin,
                "Claude Code is signed in with an API key, not a Claude subscription",
            ),
            Self::Unavailable => (
                ErrorCode::UpstreamUnavailable,
                "Claude Code could not be checked",
            ),
        };
        Err(AppError::new(code, message))
    }
}

/// Reads the state of the user's Claude Code.
pub trait ClaudeConnection: Send + Sync {
    /// The state now. Never fails: a check that cannot be made is `Unavailable`.
    fn status(&self) -> ClaudeStatus;
}
