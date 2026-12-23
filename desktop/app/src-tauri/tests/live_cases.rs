//! Live statute + case check (phase-7 exit), IGNORED by default: one Sonnet 5.5 question that needs
//! both a code provision and a Supreme Court decision, through the real composition over the real
//! `phlaws.db` and `phcases.db`, on this Mac's signed-in Claude Code. Run by hand:
//! `LEXPH_LIVE_REPORT=report.json cargo test -p lexph-app --test
//! live_cases -- --ignored`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::path::PathBuf;

use lexph_app::commands::{ask, chats};
use lexph_app::composition::Composition;
use lexph_app::law::{LawPaths, open_and_install_all};
use serde_json::{Value, json};

const QUESTION: &str = "Under the Revised Penal Code, what did Article 335 on rape originally \
                        say, and which Supreme Court decision addressed the sweetheart defense in \
                        a rape case? Cite the article and the G.R. number.";

fn data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// The real composition over both real indexes, warmed.
fn open_app(dir: &std::path::Path) -> Composition {
    let core = support::live_composition(dir, env!("CARGO_BIN_EXE_lexph"));
    let paths = LawPaths {
        db: data().join("phlaws.db"),
        cases_db: data().join("phcases.db"),
        model_dir: data().join("model"),
    };
    open_and_install_all(&core, &paths).unwrap();
    core.warm_law().unwrap();
    core
}

fn ask_sonnet(core: &Composition) -> Vec<Value> {
    let chat = serde_json::to_value(chats::create(core, None).unwrap()).unwrap();
    let chat_id = chat["chat"]["id"].as_str().unwrap().to_owned();
    let mut events = Vec::new();
    ask::ask_now(
        core,
        &chat_id,
        (QUESTION, Some("claude-sonnet-5-5")),
        &mut |e| {
            events.push(serde_json::to_value(e).unwrap());
            true
        },
    )
    .unwrap();
    events
}

fn summary(events: &[Value]) -> Value {
    let of = |name: &str| -> Vec<Value> {
        events
            .iter()
            .filter(|e| e["event"] == name)
            .map(|e| e["data"].clone())
            .collect()
    };
    let done = of("done").pop().unwrap_or(Value::Null);
    json!({
        "searches": of("search"),
        "citations": of("citation"),
        "error": of("error"),
        "usage": done["usage"],
        "stopReason": done["message"]["stopReason"],
        "text": done["message"]["text"],
    })
}

#[test]
#[ignore = "uses this Mac's Claude plan and needs desktop/data; run by hand"]
fn one_question_cites_a_code_provision_and_a_decision() {
    let dir = tempfile::tempdir().unwrap();
    let core = open_app(dir.path());

    let report = summary(&ask_sonnet(&core));

    if let Ok(path) = std::env::var("LEXPH_LIVE_REPORT") {
        std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
    let kinds: Vec<_> = report["citations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["kind"].clone())
        .collect();
    assert!(
        kinds.contains(&json!("law")) && kinds.contains(&json!("case")),
        "{report}"
    );
}
