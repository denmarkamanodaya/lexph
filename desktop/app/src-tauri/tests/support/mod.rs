//! Shared setup for the command tests: a composition on a temp dir with a settable clock.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(dead_code)]

use lexph_adapters::system::SystemClock;
use lexph_app::ai::{AiPorts, claude_code_config};
use lexph_app::composition::Composition;
use lexph_core::domain::model_request::FollowUps;
use lexph_core::ports::ClaudeStatus;
use lexph_pdf::LopdfTextReader;
use lexph_testkit::fakes::{
    FixedClock, FixedConnection, FixedFollowUps, MemoryLogger, Script, ScriptedModel,
};
use lexph_testkit::world::{START_MS, default_script};
use std::path::Path;
use std::sync::Arc;

/// The production ports on this Mac's own signed-in Claude Code, with the `lexph` binary under
/// test as the tool shim (the live tests).
pub fn live_composition(dir: &Path, shim: &str) -> Composition {
    let mut config = claude_code_config().unwrap();
    config.shim = shim.into();
    let ai = AiPorts::claude_code(config);
    Composition::with_ports(dir, Box::new(SystemClock), ai).unwrap()
}

/// A composition on a temp dir with a settable clock.
pub struct TestApp {
    /// The composition under test.
    pub core: Composition,
    /// Its clock.
    pub clock: Arc<FixedClock>,
    /// Its app data dir (kept alive with the app).
    pub dir: tempfile::TempDir,
    /// The state of its Claude Code (ready until changed).
    pub connection: FixedConnection,
    /// Its warning log.
    pub log: Arc<MemoryLogger>,
}

impl TestApp {
    /// An app whose model answers with the default script.
    pub fn new() -> Self {
        Self::answering(default_script(), FollowUps::default())
    }

    /// An app whose model plays `script` and suggests `follow_ups`; real PDF text reader.
    pub fn answering(script: Script, follow_ups: FollowUps) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let clock = Arc::new(FixedClock::at(START_MS));
        let connection = FixedConnection::at(ClaudeStatus::Ready);
        let log = Arc::new(MemoryLogger::default());
        let ai = AiPorts {
            model: Arc::new(ScriptedModel::new(script)),
            follow_ups: Arc::new(FixedFollowUps::returning(follow_ups)),
            connection: Arc::new(connection.clone()),
            reader: Box::new(LopdfTextReader),
            log: log.clone(),
        };
        let clock_port = Box::new(Arc::clone(&clock));
        let core = Composition::with_ports(dir.path(), clock_port, ai).unwrap();
        Self {
            core,
            clock,
            dir,
            connection,
            log,
        }
    }
}
