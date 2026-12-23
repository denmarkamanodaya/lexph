//! The whole path of one question on the stand-in `claude`: ask, the child process, the `lexph
//! mcp` shim (the real binary), the socket, the document tools, the page citation and the stored
//! answer. Only the Claude account is missing.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_adapters::system::SystemClock;
use lexph_app::ai::{AiPorts, claude_code_config};
use lexph_app::commands::upload::RawChunk;
use lexph_app::commands::{ask, chats, docs, settings, upload};
use lexph_app::composition::Composition;
use lexph_testkit::claude::StandIn;
use serde_json::{Value, json};
use std::path::Path;

fn open_app(dir: &Path, claude: &StandIn) -> Composition {
    let mut config = claude_code_config().unwrap();
    config.candidates = vec![claude.program()];
    config.shim = env!("CARGO_BIN_EXE_lexph").into();
    let ai = AiPorts::claude_code(config);
    Composition::with_ports(dir, Box::new(SystemClock), ai).unwrap()
}

fn ready_doc(core: &Composition) -> String {
    let text = |p| format!("Page {p}. The Court ruled on point {p}.");
    let pdf = lexph_testkit::pdf::make_pdf_with_text(3, |_| 0, text);
    let id = docs::create(core, "Cruz.pdf", pdf.len() as u64)
        .unwrap()
        .doc
        .id;
    let raw = RawChunk {
        doc_id: Some(id.clone()),
        offset: Some("0".into()),
        body: Some(pdf),
    };
    upload::chunk(core, &raw).unwrap();
    docs::confirm(core, &id).unwrap();
    docs::process(core, &id).unwrap();
    id
}

#[test]
fn a_question_about_a_pdf_travels_through_the_shim_and_comes_back_with_its_page() {
    let home = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let claude = StandIn::install(home.path());
    let read = json!({ "document": "D1", "from_page": 2, "to_page": 2 });
    claude.play_steps(&[
        json!({ "line": { "type": "system", "subtype": "init", "apiKeySource": "none" } }),
        json!({ "call": { "name": "read_document_pages", "arguments": read } }),
        json!({ "text": "It was held. [[S1]]" }),
        json!({ "line": { "type": "result", "is_error": false, "stop_reason": "end_turn" } }),
    ]);
    let core = open_app(data.path(), &claude);
    let doc = ready_doc(&core);
    let chat = chats::create(&core, Some(std::slice::from_ref(&doc))).unwrap();
    let mut events: Vec<Value> = Vec::new();

    let id = chat.chat.summary.id;
    ask::ask_now(&core, &id, ("What was held?", None), &mut |e| {
        events.push(serde_json::to_value(e).unwrap());
        true
    })
    .unwrap();

    let status = settings::claude_status(&core).unwrap();
    assert_eq!(serde_json::to_value(status).unwrap()["status"], "ready");
    let citation = events.iter().find(|e| e["event"] == "citation").unwrap();
    assert_eq!(citation["data"]["docId"], doc.as_str());
    assert_eq!(citation["data"]["page"], 2);
    let last = events.last().unwrap();
    assert_eq!(last["event"], "done", "{last}");
    assert_eq!(last["data"]["message"]["text"], "It was held. [1]");
}
