//! `search_offline` (docs/desktop/phases/phase-9-search-only.md): works with no Claude key,
//! stores the turn, and on the real indexes finds the provision and the decision asked about.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use lexph_app::commands::{chats, search};
use lexph_app::law::{LawPaths, open_and_install_all};
use lexph_core::ports::ClaudeStatus;
use lexph_testkit::fakes::{MemoryCaseSearch, MemoryLawSearch};
use serde_json::{Value, json};
use std::path::PathBuf;
use support::TestApp;

fn wire<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

fn new_chat(app: &TestApp) -> String {
    wire(&chats::create(&app.core, None).unwrap())["chat"]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn titles(answer: &Value) -> Vec<String> {
    answer["message"]["citations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["docTitle"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn searches_without_claude_code_and_stores_the_turn() {
    let app = TestApp::new();
    app.core.install_law(Box::new(MemoryLawSearch::sample()));
    app.core.install_cases(Box::new(MemoryCaseSearch::sample()));
    app.connection.set(ClaudeStatus::NotInstalled);
    let chat = new_chat(&app);

    let answer = wire(&search::search_now(&app.core, &chat, "violence against women").unwrap());

    let message = &answer["message"];
    assert_eq!(message["role"], json!("assistant"));
    assert_eq!(message["stopReason"], json!("search_only"));
    assert_eq!(message["model"], Value::Null);
    assert_eq!(message["usage"], Value::Null);
    assert_eq!(message["citations"][0]["kind"], json!("law"));
    assert_eq!(message["citations"][0]["n"], json!(1));
    let stored = wire(&chats::get(&app.core, &chat).unwrap());
    assert_eq!(stored["messages"].as_array().unwrap().len(), 2);
    assert_eq!(stored["messages"][1], *message);
}

#[test]
fn refuses_an_empty_question_and_a_bad_chat_id() {
    let app = TestApp::new();
    let chat = new_chat(&app);

    let empty = search::search_now(&app.core, &chat, "").unwrap_err();
    let bad_id = search::search_now(&app.core, "nope", "violence").unwrap_err();

    assert_eq!(empty.code, "VALIDATION_FAILED");
    assert_eq!(bad_id.code, "VALIDATION_FAILED");
}

fn real_data() -> LawPaths {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    LawPaths {
        db: data.join("phlaws.db"),
        cases_db: data.join("phcases.db"),
        model_dir: data.join("model"),
    }
}

#[test]
#[ignore = "needs desktop/data (phlaws.db + phcases.db + model); run by ci-local when present"]
fn the_real_indexes_find_ra_9262_sec_26_and_a_named_decision() {
    let app = TestApp::new();
    open_and_install_all(&app.core, &real_data()).unwrap();
    app.connection.set(ClaudeStatus::NotInstalled);
    let chat = new_chat(&app);

    let law =
        wire(&search::search_now(&app.core, &chat, "battered woman syndrome defense").unwrap());
    let case = wire(&search::search_now(&app.core, &chat, "G.R. No. 135981").unwrap());

    let law_titles = titles(&law);
    eprintln!("law: {law_titles:?}\ncase: {:?}", titles(&case));
    assert!(
        law_titles
            .iter()
            .any(|t| t.contains("9262") && t.contains("26"))
    );
    assert!(
        titles(&case)
            .iter()
            .any(|t| t.starts_with("G.R. No. 135981"))
    );
}
