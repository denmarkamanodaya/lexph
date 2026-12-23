//! Tool calls and citations in the ask use case (docs/desktop/phases/phase-10-claude-subscription.md
//! §2 and §3): which tools a question offers, the caps, refused input, and how passage marks
//! become numbered citations.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod ask_support;

use ask_support::*;
use lexph_core::domain::model_request::{
    RawCaseSearchInput, RawDocSearchInput, RawGetCaseInput, RawReadPagesInput, RawSearchInput,
    ToolAnswer, ToolInput,
};
use lexph_core::limits::{DOC_RESULT_CHARS, MAX_DOC_CALLS, MAX_TOOL_CALLS};
use lexph_core::model::CitationKind;
use lexph_core::ports::{ChatStore, NeverCancelled};
use lexph_core::usecases::ask::{Question, ask};
use lexph_testkit::builders::chat;
use lexph_testkit::fakes::Step;
use lexph_testkit::world::{START_MS, World};

fn search_cases(query: &str) -> Step {
    Step::Call(ToolInput::SearchCases(RawCaseSearchInput {
        query: Some(query.into()),
        ..RawCaseSearchInput::default()
    }))
}

fn get_case(case: &str) -> Step {
    Step::Call(ToolInput::GetCase(RawGetCaseInput {
        case: Some(case.into()),
        focus: Some("syndrome".into()),
    }))
}

fn search_doc(document: Option<&str>, query: &str) -> Step {
    Step::Call(ToolInput::SearchDocument(RawDocSearchInput {
        document: document.map(Into::into),
        query: Some(query.into()),
        limit: None,
    }))
}

fn read_pages(document: &str, from: i64, to: i64) -> Step {
    Step::Call(ToolInput::ReadPages(RawReadPagesInput {
        document: Some(document.into()),
        from_page: Some(from),
        to_page: Some(to),
    }))
}

fn answers_to(w: &World) -> Vec<ToolAnswer> {
    run(w, "q", &mut Recorder::default()).unwrap();
    w.model.answers()
}

#[test]
fn numbers_passages_across_calls_and_cites_each_with_its_own_kind() {
    let steps = vec![
        search_laws("RA 9262 Sec. 5"),
        get_case("G.R. No. 900001"),
        say("Case [[S4]], law [[S1]], case again [[S4]]."),
    ];
    let w = world_playing(&[], steps);
    let mut sink = Recorder::default();

    let done = run(&w, "q", &mut sink).unwrap();

    let ids: Vec<_> = w
        .model
        .answers()
        .iter()
        .flat_map(|a| passages(a).iter().map(|p| p.id.clone()).collect::<Vec<_>>())
        .collect();
    assert_eq!(ids, ["S1", "S2", "S3", "S4"]);
    assert_eq!(done.message.text, "Case [1], law [2], case again [1].");
    let kinds: Vec<_> = done
        .message
        .citations
        .iter()
        .map(|c| (c.n, c.kind))
        .collect();
    assert_eq!(kinds, [(1, CitationKind::Case), (2, CitationKind::Law)]);
    // The second mention is plain text: the card is sent once.
    assert_eq!(sink.citations.len(), 2);
    assert!(sink.events.contains(&"text: [1]".to_owned()));
}

#[test]
fn a_mark_for_a_passage_that_was_never_sent_is_dropped() {
    let w = world_playing(
        &[],
        vec![
            say("Made up [[S1]]."),
            search_laws("RA 9262 Sec. 5"),
            say(" No [[S99]]."),
        ],
    );

    let done = run(&w, "q", &mut Recorder::default()).unwrap();

    assert_eq!(done.message.text, "Made up. No.");
    assert_eq!(done.message.citations, vec![]);
}

#[test]
fn a_law_citation_links_its_source() {
    let w = world_playing(
        &[],
        vec![search_laws("RA 9262 Sec. 5"), say("Acts [[S1]].")],
    );

    let done = run(&w, "q", &mut Recorder::default()).unwrap();

    let c = &done.message.citations[0];
    assert_eq!(c.doc_title, "Republic Act No. 9262 \u{b7} SEC. 5");
    assert_eq!((c.page, c.doc_id.clone()), (None, None));
    assert_eq!(
        c.source_url.as_deref(),
        Some("https://lawphil.net/fake/9262")
    );
}

#[test]
fn laws_and_cases_share_one_cap_and_later_calls_are_refused() {
    let steps = vec![
        search_laws("RA 9262 Sec. 5"),
        search_cases("syndrome"),
        get_case("G.R. No. 900002"),
        search_cases("libel"),
        search_laws("RA 9262"),
    ];
    let w = world_playing(&[], steps);

    let answers = answers_to(&w);

    assert_eq!(MAX_TOOL_CALLS, 3);
    assert!(answers[..3].iter().all(|a| !passages(a).is_empty()));
    assert!(answers[3..].iter().all(|a| is_error(a, "limit")));
}

#[test]
fn a_bad_input_is_refused_and_counts_against_the_cap() {
    let bad = Step::Call(ToolInput::SearchLaws(RawSearchInput::default()));
    let mut steps = vec![bad; MAX_TOOL_CALLS];
    steps.push(search_laws("RA 9262 Sec. 5"));
    let w = world_playing(&[], steps);
    let mut sink = Recorder::default();

    run(&w, "q", &mut sink).unwrap();

    let answers = w.model.answers();
    assert!(answers[..3].iter().all(|a| is_error(a, "query")));
    assert!(is_error(&answers[3], "limit"));
    assert!(!sink.events.iter().any(|e| e.starts_with("search:")));
}

#[test]
fn an_empty_case_search_says_no_decisions_were_found_and_reports_its_kind() {
    let w = world_playing(&[], vec![search_cases("zzzz qqqq")]);
    let mut sink = Recorder::default();

    run(&w, "q", &mut sink).unwrap();

    assert!(matches!(w.model.answers()[0], ToolAnswer::Nothing(t) if t.contains("decisions")));
    assert!(sink.events.contains(&"search:zzzz qqqq:0:case".to_owned()));
}

#[test]
fn a_chat_with_statutes_off_offers_and_answers_no_index_call() {
    let w = world_playing(&[], vec![search_laws("RA 9262"), search_cases("libel")]);
    let mut off = chat("00000000000000c2", START_MS - 1000, &[]);
    off.statutes = false;
    w.store.create_chat(&off).unwrap();
    let question = Question {
        chat_id: &off.id,
        text: "q",
        model: None,
    };

    ask(
        &w.ask(),
        question,
        &mut Recorder::default(),
        &NeverCancelled,
    )
    .unwrap();

    let request = &w.model.requests()[0];
    assert!(!request.statutes_on && !request.cases_on);
    assert!(
        w.model
            .answers()
            .iter()
            .all(|a| is_error(a, "not available"))
    );
}

#[test]
fn each_index_is_offered_only_when_it_is_installed() {
    for (law, cases) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut w = world_playing(&[], vec![]);
        w.law = w.law.filter(|_| law);
        w.cases = w.cases.filter(|_| cases);

        run(&w, "q", &mut Recorder::default()).unwrap();

        let request = &w.model.requests()[0];
        assert_eq!((request.statutes_on, request.cases_on), (law, cases));
    }
}

#[test]
fn a_document_search_cites_the_page_it_found() {
    let w = world_playing(
        &[D],
        vec![
            search_doc(None, "lease rescinded"),
            say("Rescinded [[S1]]."),
        ],
    );
    w.add_doc(D, &["Facts of the case.", "The lease was rescinded."]);
    let mut sink = Recorder::default();

    let done = run(&w, "q", &mut sink).unwrap();

    let answers = w.model.answers();
    let found = &passages(&answers[0])[0];
    assert_eq!(found.title, format!("Doc {D}, page 2"));
    assert_eq!(found.text, "The lease was rescinded.");
    let c = &done.message.citations[0];
    assert_eq!(
        (c.kind, c.doc_id.as_deref(), c.page),
        (CitationKind::Doc, Some(D), Some(2))
    );
    assert!(
        sink.events
            .contains(&"search:lease rescinded:1:doc".to_owned())
    );
}

#[test]
fn reads_pages_only_of_attached_documents_and_inside_their_range() {
    let steps = vec![
        read_pages("d2", 2, 9),
        read_pages("D3", 1, 1),
        read_pages("D1", 0, 1),
        read_pages("D1", 2, 1),
        search_doc(None, "text"),
    ];
    let w = world_playing(&[D, P], steps);
    w.add_doc(D, &["a", "b"]);
    w.add_doc(P, &["c", "d", "  "]);

    let answers = answers_to(&w);

    let pages: Vec<_> = passages(&answers[0])
        .iter()
        .map(|p| p.text.clone())
        .collect();
    assert_eq!(pages[0], "d");
    assert!(
        pages[1].contains("no readable text"),
        "a scan is said plainly"
    );
    assert_eq!(pages.len(), 2);
    assert!(is_error(&answers[1], "D1, D2"));
    assert!(is_error(&answers[2], "within 1-2"));
    assert!(is_error(&answers[3], "within 1-2"));
    assert!(is_error(&answers[4], "D1, D2"), "which document is unclear");
}

#[test]
fn document_calls_have_their_own_cap() {
    let mut steps = vec![read_pages("D1", 1, 1); MAX_DOC_CALLS + 1];
    steps.push(search_laws("RA 9262 Sec. 5"));
    let w = world_playing(&[D], steps);
    w.add_doc(D, &["a"]);

    let answers = answers_to(&w);

    assert!(
        answers[..MAX_DOC_CALLS]
            .iter()
            .all(|a| !passages(a).is_empty())
    );
    assert!(is_error(&answers[MAX_DOC_CALLS], "limit"));
    assert_ne!(passages(&answers[MAX_DOC_CALLS + 1]), []);
}

#[test]
fn one_read_returns_a_bounded_number_of_pages_and_characters() {
    let long = "x".repeat(DOC_RESULT_CHARS / 2);
    let w = world_playing(
        &[D, P],
        vec![read_pages("D1", 1, 50), read_pages("D2", 1, 3)],
    );
    w.add_doc(D, &["a"; 50]);
    w.add_doc(P, &[&long, &long, &long]);

    let answers = answers_to(&w);

    assert_eq!(passages(&answers[0]).len(), 20);
    assert_eq!(passages(&answers[1]).len(), 2);
}
