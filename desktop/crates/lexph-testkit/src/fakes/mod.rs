//! In-memory fakes of every driven port.

mod answer;
mod clock_ids;
mod connection;
mod memory_case;
mod memory_chats;
mod memory_docs;
mod memory_files;
mod memory_law;
mod memory_misc;
mod memory_pages;
mod memory_settings;
mod memory_store;
mod processing;

pub use answer::{CancelFlag, FixedFollowUps, Script, ScriptedModel, Step};
pub use clock_ids::{FixedClock, SequenceIds};
pub use connection::FixedConnection;
pub use memory_case::{FakeDecision, MemoryCaseSearch};
pub use memory_files::MemoryFiles;
pub use memory_law::{FakeProvision, MemoryLawSearch};
pub use memory_store::MemoryStore;
pub use processing::{FakeTextReader, MemoryLogger, fake_pdf};
