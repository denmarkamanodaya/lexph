//! A `ClaudeConnection` with a state the test sets.

use lexph_core::ports::{ClaudeConnection, ClaudeStatus};
use std::sync::{Arc, Mutex, PoisonError};

/// Reports the state it was last set to; clones share it.
#[derive(Debug, Clone)]
pub struct FixedConnection(Arc<Mutex<ClaudeStatus>>);

impl FixedConnection {
    /// A connection in `status`.
    #[must_use]
    pub fn at(status: ClaudeStatus) -> Self {
        Self(Arc::new(Mutex::new(status)))
    }

    /// Changes the state.
    pub fn set(&self, status: ClaudeStatus) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = status;
    }
}

impl ClaudeConnection for FixedConnection {
    fn status(&self) -> ClaudeStatus {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
