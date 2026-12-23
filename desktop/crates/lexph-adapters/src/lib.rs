//! `LexPH` driven adapters: the SQLite store (docs, chats, messages, projects, usage), the disk file store, the system clock, random ids the stderr warning log, and the removal of the old Keychain key.
//! Plan: docs/desktop/phases/phase-1-core-storage.md §4; phase-10 (page texts).

pub mod disk_file_store;
pub mod keychain;
pub mod log;
pub mod sqlite;
pub mod system;
