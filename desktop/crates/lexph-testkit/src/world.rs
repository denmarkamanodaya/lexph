//! `World`: every fake wired together, with the use-case deps built from it.

use crate::fakes::{
    FakeTextReader, FixedClock, FixedConnection, FixedFollowUps, MemoryFiles, MemoryStore, Script,
    ScriptedModel, SequenceIds, Step,
};
use lexph_core::domain::model_request::{AnswerEnd, FollowUps};
use lexph_core::model::{Doc, DocStatus, Usage};
use lexph_core::ports::{ClaudeStatus, DocStore, PageStore};
use lexph_core::usecases::ask::{AskConfig, AskDeps};
use lexph_core::usecases::chats::ChatDeps;
use lexph_core::usecases::docs::LibraryDeps;
use lexph_core::usecases::processing::ProcessingDeps;
use lexph_core::usecases::projects::ProjectDeps;
use lexph_core::usecases::search::SearchDeps;
use lexph_core::usecases::upload::UploadDeps;

/// The instant every world starts at: 2026-11-12T01:00:00.000Z.
pub const START_MS: i64 = 1_794_445_200_000;

/// The models the ask deps allow, first = default.
pub const MODEL_IDS: [&str; 2] = ["claude-sonnet-5-5", "claude-haiku-5-5"];

/// Usage of the default scripted answer.
pub const ANSWER_USAGE: Usage = Usage {
    input: 100,
    output: 20,
    cache_read: 5,
    cache_write: 7,
};

/// The default script: one text piece, then `end_turn`.
#[must_use]
pub fn default_script() -> Script {
    Script {
        steps: vec![Step::Text("Answer.".into())],
        end: Ok(AnswerEnd {
            usage: ANSWER_USAGE,
            stop_reason: Some("end_turn".into()),
        }),
    }
}

/// Every fake, wired together.
#[derive(Debug)]
pub struct World {
    /// Docs, chats, projects, usage and auth state.
    pub store: MemoryStore,
    /// PDF bytes.
    pub files: MemoryFiles,
    /// Time.
    pub clock: FixedClock,
    /// Ids.
    pub ids: SequenceIds,
    /// Reads [`crate::fakes::fake_pdf`] files.
    pub reader: FakeTextReader,
    /// The Claude connection (ready unless set otherwise).
    pub connection: FixedConnection,
    /// The answer model ([`default_script`] unless replaced).
    pub model: ScriptedModel,
    /// Follow-ups (none unless replaced).
    pub follow_ups: FixedFollowUps,
    /// Questions per day for ask.
    pub daily_cap: u32,
    /// The law index ask may search (none unless set: no tools are sent then).
    pub law: Option<crate::fakes::MemoryLawSearch>,
    /// The decisions index ask may search (none unless set: no case tools are sent then).
    pub cases: Option<crate::fakes::MemoryCaseSearch>,
}

impl Default for World {
    fn default() -> Self {
        Self {
            store: MemoryStore::new(),
            files: MemoryFiles::new(),
            clock: FixedClock::at(START_MS),
            ids: SequenceIds::default(),
            reader: FakeTextReader,
            connection: FixedConnection::at(ClaudeStatus::Ready),
            model: ScriptedModel::new(default_script()),
            follow_ups: FixedFollowUps::returning(FollowUps::default()),
            daily_cap: 100,
            law: None,
            cases: None,
        }
    }
}

impl World {
    /// A fresh world.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores a ready doc titled `Doc <id>` whose pages hold `texts`.
    ///
    /// # Panics
    /// When the store refuses it (a test-setup failure).
    pub fn add_doc(&self, id: &str, texts: &[&str]) -> Doc {
        let doc = crate::builders::doc(id, DocStatus::Ready);
        self.store.create_doc(&doc).unwrap();
        let texts: Vec<String> = texts.iter().map(|t| (*t).to_owned()).collect();
        self.store.replace_pages(id, &texts).unwrap();
        doc
    }

    /// The library deps.
    #[must_use]
    pub fn library(&self) -> LibraryDeps<'_> {
        LibraryDeps {
            docs: &self.store,
            chats: &self.store,
            files: &self.files,
            clock: &self.clock,
            ids: &self.ids,
        }
    }

    /// The processing deps.
    #[must_use]
    pub fn processing(&self) -> ProcessingDeps<'_> {
        ProcessingDeps {
            docs: &self.store,
            files: &self.files,
            reader: &self.reader,
            pages: &self.store,
        }
    }

    /// The ask deps: [`MODEL_IDS`], 20 history turns.
    #[must_use]
    pub fn ask(&self) -> AskDeps<'_> {
        AskDeps {
            chats: &self.store,
            docs: &self.store,
            pages: &self.store,
            connection: &self.connection,
            model: &self.model,
            follow_ups: &self.follow_ups,
            law: self.law_port(),
            cases: self.case_port(),
            meter: &self.store,
            ids: &self.ids,
            clock: &self.clock,
            config: AskConfig {
                model_ids: &MODEL_IDS,
                max_history_turns: 20,
                daily_question_cap: self.daily_cap,
            },
        }
    }

    /// The search-only deps (phase 9): the same law and case indexes as [`World::ask`].
    #[must_use]
    pub fn search(&self) -> SearchDeps<'_> {
        SearchDeps {
            chats: &self.store,
            ids: &self.ids,
            clock: &self.clock,
            law: self.law_port(),
            cases: self.case_port(),
        }
    }

    fn law_port(&self) -> Option<&dyn lexph_core::ports::LawSearch> {
        self.law
            .as_ref()
            .map(|l| l as &dyn lexph_core::ports::LawSearch)
    }

    fn case_port(&self) -> Option<&dyn lexph_core::ports::CaseSearch> {
        self.cases
            .as_ref()
            .map(|c| c as &dyn lexph_core::ports::CaseSearch)
    }

    /// The upload deps.
    #[must_use]
    pub fn upload(&self) -> UploadDeps<'_> {
        UploadDeps {
            docs: &self.store,
            files: &self.files,
        }
    }

    /// The chat deps with an attach cap of 5.
    #[must_use]
    pub fn chats(&self) -> ChatDeps<'_> {
        ChatDeps {
            chats: &self.store,
            docs: &self.store,
            projects: &self.store,
            clock: &self.clock,
            ids: &self.ids,
            max_attached_docs: 5,
        }
    }

    /// The project deps.
    #[must_use]
    pub fn projects(&self) -> ProjectDeps<'_> {
        ProjectDeps {
            projects: &self.store,
            chats: &self.store,
            clock: &self.clock,
            ids: &self.ids,
        }
    }
}
