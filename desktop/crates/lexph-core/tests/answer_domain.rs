//! Model turns and citation cards (pure domain rules).

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_core::domain::citation::{found_citation, page_citation};
use lexph_core::domain::model_request::{AttachedDoc, ModelTurn, SearchResult};
use lexph_core::domain::model_turns::build_model_turns;
use lexph_core::domain::pages::{PageRange, PageText};
use lexph_core::model::{CitationKind, Message, Role};

fn msg(role: Role, text: &str) -> Message {
    Message {
        id: String::new(),
        role,
        text: text.into(),
        citations: vec![],
        usage: None,
        model: None,
        stop_reason: None,
        at_ms: 0,
        duration_ms: None,
        follow_ups: vec![],
    }
}

fn texts(turns: &[ModelTurn]) -> Vec<(Role, String)> {
    turns.iter().map(|t| (t.role, t.text.clone())).collect()
}

#[test]
fn keeps_the_last_20_from_a_user_turn_merges_roles_and_fills_empty_text() {
    let mut history = vec![msg(Role::Assistant, "dropped")];
    for i in 0..10 {
        history.push(msg(Role::User, &format!("u{i}")));
        history.push(msg(Role::Assistant, if i == 1 { "" } else { "a" }));
    }
    history.push(msg(Role::User, "u9b"));

    let turns = build_model_turns(&history, "Q", 20);

    let t = texts(&turns);
    assert_eq!(t[0], (Role::User, "u1".into()));
    assert_eq!(t[1], (Role::Assistant, "(no answer)".into()));
    assert_eq!(t.last().unwrap(), &(Role::User, "u9b\n\nQ".into()));
    assert!(t.windows(2).all(|w| w[0].0 != w[1].0));
}

#[test]
fn no_history_window_sends_only_the_question() {
    let turns = build_model_turns(&[msg(Role::User, "x")], "Q", 0);
    assert_eq!(texts(&turns), [(Role::User, "Q".to_owned())]);
}

#[test]
fn a_page_card_names_the_document_and_its_page() {
    let doc = AttachedDoc {
        doc_id: "doc-2".into(),
        title: "Genosa".into(),
        pages: PageRange {
            start_page: 101,
            end_page: 200,
        },
    };
    let page = PageText {
        page: 103,
        text: "a\r\nb\rc".into(),
    };

    let c = page_citation(2, &doc, &page);

    assert_eq!(
        (c.n, c.doc_id.as_deref(), c.doc_title.as_str()),
        (2, Some("doc-2"), "Genosa")
    );
    assert_eq!(
        (c.page, c.end_page, c.quote.as_str()),
        (Some(103), Some(103), "a\nb\nc")
    );
    assert_eq!((c.kind, c.source_url), (CitationKind::Doc, None));
}

#[test]
fn a_law_card_keeps_its_source_link_and_caps_title_and_quote() {
    let result = SearchResult {
        source: "https://lawphil.net/x#sec26".into(),
        title: "\u{f1}".repeat(300),
        text: "q".repeat(5000),
    };

    let c = found_citation(1, CitationKind::Law, &result);

    assert_eq!((c.kind, c.doc_id, c.page), (CitationKind::Law, None, None));
    assert_eq!(c.source_url.as_deref(), Some("https://lawphil.net/x#sec26"));
    assert_eq!((c.doc_title.chars().count(), c.quote.len()), (200, 4000));
}
