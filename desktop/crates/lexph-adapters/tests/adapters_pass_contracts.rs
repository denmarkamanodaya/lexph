//! The real adapters keep every port contract (the same suites the in-memory fakes pass).

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_adapters::disk_file_store::DiskFileStore;
use lexph_adapters::sqlite::SqliteStore;
use lexph_core::ports::ProjectStore;
use lexph_testkit::builders::project;
use lexph_testkit::contract::{
    chat_store_contract, doc_store_contract, file_store_contract, project_store_contract,
    usage_meter_contract,
};

fn memory() -> SqliteStore {
    SqliteStore::open_in_memory().unwrap()
}

/// A store holding the project the chat contract moves chats into (chats reference projects).
fn with_project() -> SqliteStore {
    let store = memory();
    store
        .create_project(&project("00000000000000f1", "Torts"), 50)
        .unwrap();
    store
}

#[test]
fn sqlite_keeps_the_doc_store_contract() {
    doc_store_contract(memory);
}

#[test]
fn sqlite_keeps_the_chat_store_contract() {
    chat_store_contract(with_project);
}

#[test]
fn sqlite_keeps_the_project_store_contract() {
    project_store_contract(memory);
}

#[test]
fn sqlite_keeps_the_usage_meter_contract() {
    usage_meter_contract(memory);
}

#[test]
fn sqlite_on_a_file_survives_a_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lexph.db");
    SqliteStore::open(&path)
        .unwrap()
        .create_project(&project("0000000000000001", "A"), 50)
        .unwrap();

    let reopened = SqliteStore::open(&path).unwrap();

    assert_eq!(reopened.list_projects().unwrap().len(), 1);
}

#[test]
fn disk_keeps_the_file_store_contract() {
    let dirs = std::cell::RefCell::new(Vec::new());
    let make = || {
        let dir = tempfile::tempdir().unwrap();
        let store = DiskFileStore::open(&dir.path().join("docs")).unwrap();
        dirs.borrow_mut().push(dir);
        store
    };
    file_store_contract(make, DiskFileStore::stored);
}

#[test]
fn sqlite_keeps_the_settings_store_contract() {
    lexph_testkit::contract::settings_store_contract(memory);
}

#[test]
fn sqlite_keeps_the_page_store_contract() {
    lexph_testkit::contract::page_store_contract(memory);
}

/// The real login Keychain, on a throwaway service name.
#[test]
fn deletes_a_saved_key_and_succeeds_when_there_is_none() {
    use lexph_adapters::keychain::delete_saved_key;
    use security_framework::passwords::{get_generic_password, set_generic_password};
    let service = format!("ph.lexph.desktop.test-{}", std::process::id());
    set_generic_password(&service, "legacy", b"sk-ant-test").unwrap();

    delete_saved_key(&service, "legacy").unwrap();

    assert!(get_generic_password(&service, "legacy").is_err());
    delete_saved_key(&service, "legacy").unwrap();
}
