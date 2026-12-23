//! The composition root: builds every adapter once, binds them to the use cases' deps, and holds
//! the running asks. The only place that reads configuration
//! (`lexph_contracts::config`) and this Mac's environment (`ai::claude_code_config`).

use crate::ai::{AiPorts, claude_code_config};
use crate::asks::Asks;
use lexph_adapters::disk_file_store::DiskFileStore;
use lexph_adapters::sqlite::SqliteStore;
use lexph_adapters::system::{RandomIdGenerator, SystemClock};
use lexph_contracts::config::{DAILY_QUESTION_CAP, MAX_ATTACHED_DOCS, MODEL_IDS, MODEL_LABELS};
use lexph_core::error::AppResult;
use lexph_core::limits::MAX_HISTORY_TURNS;
use lexph_core::model::Doc;
use lexph_core::ports::{
    CaseSearch, ClaudeStatus, Clock, DocStore, FileStore, IdGenerator, LawSearch,
};
use lexph_core::usecases::ask::{AskConfig, AskDeps};
use lexph_core::usecases::chats::ChatDeps;
use lexph_core::usecases::docs::LibraryDeps;
use lexph_core::usecases::processing::{self, ProcessingDeps};
use lexph_core::usecases::projects::ProjectDeps;
use lexph_core::usecases::search::SearchDeps;
use lexph_core::usecases::settings::{self, ConfigSource};
use lexph_core::usecases::upload::UploadDeps;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Everything the commands need, built once at start.
pub struct Composition {
    store: SqliteStore,
    files: DiskFileStore,
    ai: AiPorts,
    clock: Box<dyn Clock>,
    ids: Box<dyn IdGenerator>,
    /// The running asks and their cancel flags.
    pub asks: Asks,
    /// The PH law index, installed at start and warmed on a background thread.
    law: OnceLock<Box<dyn LawSearch>>,
    /// The Supreme Court decisions index (Phase 7), installed and warmed like `law`.
    cases: OnceLock<Box<dyn CaseSearch>>,
    /// The background warm-up of `law` and `cases` has finished (successfully or not).
    law_warmed: AtomicBool,
}

impl Composition {
    /// Opens the app data under `data_dir` (`lexph.db`, `docs/`) with the system clock, the
    /// user's own Claude Code.
    ///
    /// # Errors
    /// `INTERNAL` when the database, the docs folder or this program cannot be found.
    pub fn open(data_dir: &Path) -> AppResult<Self> {
        let ai = AiPorts::claude_code(claude_code_config()?);
        Self::with_ports(data_dir, Box::new(SystemClock), ai)
    }

    /// The same with an injected clock and AI ports (tests).
    ///
    /// # Errors
    /// `INTERNAL` when the database or the docs folder cannot be opened.
    pub fn with_ports(data_dir: &Path, clock: Box<dyn Clock>, ai: AiPorts) -> AppResult<Self> {
        let files = DiskFileStore::open(&data_dir.join("docs"))?;
        Ok(Self {
            store: SqliteStore::open(&data_dir.join(crate::data_dir::DB_FILE))?,
            files,
            ai,
            clock,
            ids: Box::new(RandomIdGenerator::new(SystemClock)),
            asks: Asks::default(),
            law: OnceLock::new(),
            cases: OnceLock::new(),
            law_warmed: AtomicBool::new(false),
        })
    }

    /// Makes `law` the law index at once (not warmed: a search before the warm-up ends waits for
    /// it); a second install is ignored.
    pub fn install_law(&self, law: Box<dyn LawSearch>) {
        let _ = self.law.set(law);
    }

    /// Makes `cases` the decisions index at once (not warmed); a second install is ignored.
    pub fn install_cases(&self, cases: Box<dyn CaseSearch>) {
        let _ = self.cases.set(cases);
    }

    /// Warms the installed law and case indexes (a no-op for one that is missing), then records
    /// that nothing is left to load, even when a warm-up failed, so the launch screen never waits
    /// forever.
    ///
    /// # Errors
    /// The first warm-up failure (searches of that index will then fail too).
    pub fn warm_law(&self) -> AppResult<()> {
        let law = self.law_search().map_or(Ok(()), LawSearch::warm);
        let cases = self.case_search().map_or(Ok(()), CaseSearch::warm);
        self.law_warmed.store(true, Ordering::SeqCst);
        law.and(cases)
    }

    /// The decisions index, once installed; `None` when the build has no case data.
    #[must_use]
    pub fn case_search(&self) -> Option<&dyn CaseSearch> {
        self.cases.get().map(AsRef::as_ref)
    }

    /// Whether the background warm-up of the law index has finished.
    #[must_use]
    pub fn law_warmed(&self) -> bool {
        self.law_warmed.load(Ordering::SeqCst)
    }

    /// The law index, once installed; `None` when the build has no law data.
    #[must_use]
    pub fn law_search(&self) -> Option<&dyn LawSearch> {
        self.law.get().map(AsRef::as_ref)
    }

    /// Epoch ms now.
    #[must_use]
    pub fn now_ms(&self) -> i64 {
        self.clock.now_ms()
    }

    /// A fresh local id for a failed command.
    #[must_use]
    pub fn request_id(&self) -> String {
        self.ids.new_ulid()
    }

    /// The doc and file stores the viewer reads.
    #[must_use]
    pub fn viewer(&self) -> (&dyn DocStore, &dyn FileStore) {
        (&self.store, &self.files)
    }

    /// The library deps.
    #[must_use]
    pub fn library(&self) -> LibraryDeps<'_> {
        LibraryDeps {
            docs: &self.store,
            chats: &self.store,
            files: &self.files,
            clock: self.clock.as_ref(),
            ids: self.ids.as_ref(),
        }
    }

    /// The upload deps.
    #[must_use]
    pub fn upload(&self) -> UploadDeps<'_> {
        UploadDeps {
            docs: &self.store,
            files: &self.files,
        }
    }

    /// The processing deps.
    #[must_use]
    pub fn processing(&self) -> ProcessingDeps<'_> {
        ProcessingDeps {
            docs: &self.store,
            files: &self.files,
            reader: self.ai.reader.as_ref(),
            pages: &self.store,
        }
    }

    /// Processes one confirmed doc (its page texts read and stored; then ready or failed). Runs on a blocking thread.
    ///
    /// # Errors
    /// The failure that stopped it; the doc is then `failed`.
    pub fn process_doc(&self, doc_id: &str) -> AppResult<Doc> {
        processing::process_doc(&self.processing(), doc_id)
    }

    /// Records a warning (never prompts, answers or titles).
    pub fn warn(&self, event: &str, reason: &str) {
        self.ai.log.warn(event, reason);
    }

    /// The docs to process again at start (left in `processing`, or ready without page texts from a version before 0.4).
    ///
    /// # Errors
    /// Store failures.
    pub fn docs_to_resume(&self) -> AppResult<Vec<String>> {
        processing::docs_to_resume(&self.store, &self.store)
    }

    /// The ask deps, with the daily limit in force (the user's, else the default).
    ///
    /// # Errors
    /// `INTERNAL` when the limit cannot be read (fail closed: no question without a known limit).
    pub fn ask(&self) -> AppResult<AskDeps<'_>> {
        let daily_question_cap = self.daily_question_cap()?;
        Ok(AskDeps {
            chats: &self.store,
            docs: &self.store,
            pages: &self.store,
            connection: self.ai.connection.as_ref(),
            model: self.ai.model.as_ref(),
            follow_ups: self.ai.follow_ups.as_ref(),
            law: self.law_search(),
            cases: self.case_search(),
            meter: &self.store,
            ids: self.ids.as_ref(),
            clock: self.clock.as_ref(),
            config: AskConfig {
                model_ids: &MODEL_IDS,
                max_history_turns: MAX_HISTORY_TURNS,
                daily_question_cap,
            },
        })
    }

    /// The search-only deps (phase 9): the law and case indexes, no model.
    #[must_use]
    pub fn search(&self) -> SearchDeps<'_> {
        SearchDeps {
            chats: &self.store,
            ids: self.ids.as_ref(),
            clock: self.clock.as_ref(),
            law: self.law_search(),
            cases: self.case_search(),
        }
    }

    /// The chat deps.
    #[must_use]
    pub fn chats(&self) -> ChatDeps<'_> {
        ChatDeps {
            chats: &self.store,
            docs: &self.store,
            projects: &self.store,
            clock: self.clock.as_ref(),
            ids: self.ids.as_ref(),
            max_attached_docs: MAX_ATTACHED_DOCS,
        }
    }

    /// The project deps.
    #[must_use]
    pub fn projects(&self) -> ProjectDeps<'_> {
        ProjectDeps {
            projects: &self.store,
            chats: &self.store,
            clock: self.clock.as_ref(),
            ids: self.ids.as_ref(),
        }
    }

    /// The usage meter and clock.
    #[must_use]
    pub fn usage(&self) -> (&SqliteStore, &dyn Clock) {
        (&self.store, self.clock.as_ref())
    }

    /// The client configuration source, with the daily limit in force.
    ///
    /// # Errors
    /// `INTERNAL` when the limit cannot be read.
    pub fn config(&self) -> AppResult<ConfigSource<'static>> {
        Ok(ConfigSource {
            model_ids: &MODEL_IDS,
            labels: &MODEL_LABELS,
            max_attached_docs: MAX_ATTACHED_DOCS,
            daily_question_cap: self.daily_question_cap()?,
        })
    }

    /// The state of the user's Claude Code, checked now (one short child process).
    #[must_use]
    pub fn claude_status(&self) -> ClaudeStatus {
        self.ai.connection.status()
    }

    /// The daily question limit in force.
    ///
    /// # Errors
    /// `INTERNAL` on a storage failure.
    pub fn daily_question_cap(&self) -> AppResult<u32> {
        settings::daily_question_cap(&self.store, DAILY_QUESTION_CAP)
    }

    /// Saves a new daily question limit.
    ///
    /// # Errors
    /// `VALIDATION_FAILED` outside 1..=10000; `INTERNAL` on a storage failure.
    pub fn set_daily_question_cap(&self, cap: u32) -> AppResult<u32> {
        settings::update_daily_question_cap(&self.store, cap)
    }
}
