//! The ask use case: what is stored, counted and refused, and the attached documents.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_core::domain::model_request::{AttachedDoc, FollowUps, ModelTurn};
use lexph_core::domain::pages::PageRange;
use lexph_core::error::ErrorCode;
use lexph_core::model::DocStatus;
use lexph_core::model::{Role, Usage};
use lexph_core::ports::{ChatStore, ClaudeStatus, DocStore, NeverCancelled, UsageMeter};
use lexph_core::usecases::ask::{Question, ask};
use lexph_core::util::time::utc_day;
use lexph_testkit::builders::{doc, part};
use lexph_testkit::contract::assert_code;
use lexph_testkit::fakes::FixedFollowUps;
use lexph_testkit::world::{ANSWER_USAGE, START_MS, World};

mod ask_support;

use ask_support::*;

/// A world whose model looks up a law, answers "Held [1]." and Haiku suggests "Why?" for 9 + 3
/// tokens.
fn answering_world() -> World {
    let steps = vec![search_laws("RA 9262 Sec. 5"), say("Held [[S1]]"), say(".")];
    let mut w = world_playing(&[], steps);
    let usage = Usage {
        input: 9,
        output: 3,
        cache_read: 0,
        cache_write: 0,
    };
    w.follow_ups = FixedFollowUps::returning(FollowUps {
        questions: vec!["Why?".into()],
        usage: Some(usage),
    });
    w
}

#[test]
fn streams_the_answer_and_stores_both_messages() {
    let w = answering_world();
    let mut sink = Recorder::default();

    let done = run(&w, "What was held?", &mut sink).unwrap();

    assert_eq!(
        sink.events,
        [
            "open",
            "search:RA 9262 Sec. 5:3:law",
            "text:Held",
            "citation:1",
            "text:.",
            "followups:1"
        ]
    );
    assert_eq!(done.message.text, "Held [1].");
    assert_eq!(
        (done.message.stop_reason.as_deref(), done.usage),
        (Some("end_turn"), ANSWER_USAGE)
    );
    assert_eq!(done.message.follow_ups, ["Why?"]);
    assert_eq!(done.message.citations, sink.citations);
    let stored = w.store.recent_messages(C, 10).unwrap();
    let roles: Vec<Role> = stored.iter().map(|m| m.role).collect();
    assert_eq!(roles, [Role::User, Role::Assistant]);
    assert_eq!(stored[1], done.message);
}

#[test]
fn counts_the_answer_and_follow_up_tokens_for_today() {
    let w = answering_world();

    run(&w, "What was held?", &mut Recorder::default()).unwrap();

    let today = w.store.read_usage(&utc_day(START_MS)).unwrap().today;
    assert_eq!((today.input, today.output), (109, 23));
    let asked = w.follow_ups.asked();
    assert_eq!(
        asked,
        [("What was held?".to_owned(), "Held [1].".to_owned())]
    );
}

#[test]
fn uses_the_default_model_and_refuses_one_not_allowed_before_counting() {
    let w = world_with_chat(&[]);

    run(&w, "q", &mut Recorder::default()).unwrap();
    let refused = ask(
        &w.ask(),
        Question {
            chat_id: C,
            text: "q",
            model: Some("claude-opus-5-5"),
        },
        &mut Recorder::default(),
        &NeverCancelled,
    );

    assert_eq!(w.model.requests()[0].model, "claude-sonnet-5-5");
    assert_code(refused, ErrorCode::ValidationFailed);
    assert_eq!(w.model.requests().len(), 1);
    assert_eq!(w.store.recent_messages(C, 10).unwrap().len(), 2);
}

#[test]
fn refuses_an_unknown_chat() {
    let w = World::new();

    assert_code(
        run(&w, "q", &mut Recorder::default()),
        ErrorCode::ChatNotFound,
    );
}

#[test]
fn refuses_at_the_daily_cap_with_the_wait_until_midnight_utc() {
    let mut w = world_with_chat(&[]);
    w.daily_cap = 1;
    run(&w, "first", &mut Recorder::default()).unwrap();

    let err = run(&w, "second", &mut Recorder::default()).unwrap_err();

    assert_eq!(err.code, ErrorCode::DailyCapReached);
    // START_MS is 01:00:00 UTC, so 23 hours remain.
    assert_eq!(err.retry_after_seconds, Some(23 * 3600));
    assert_eq!(w.model.requests().len(), 1);
}

#[test]
fn refuses_and_counts_nothing_unless_claude_code_is_ready() {
    let refusals = [
        (ClaudeStatus::NotInstalled, ErrorCode::ClaudeNotInstalled),
        (ClaudeStatus::NotSignedIn, ErrorCode::ClaudeNotSignedIn),
        (ClaudeStatus::KeyLogin, ErrorCode::ClaudeKeyLogin),
        (ClaudeStatus::Unavailable, ErrorCode::UpstreamUnavailable),
    ];
    for (status, code) in refusals {
        let mut w = world_with_chat(&[]);
        w.daily_cap = 1;
        w.connection.set(status);

        assert_code(run(&w, "q", &mut Recorder::default()), code);

        assert_eq!(w.model.requests().len(), 0);
        assert_eq!(w.store.recent_messages(C, 10).unwrap().len(), 0);
        // The refused question used none of today's one allowed question.
        w.connection.set(ClaudeStatus::Ready);
        run(&w, "q", &mut Recorder::default()).unwrap();
    }
}

#[test]
fn refuses_an_attachment_that_is_not_ready_or_not_read() {
    for attached in [doc(D, DocStatus::Processing), doc(D, DocStatus::Ready)] {
        let w = world_with_chat(&[D]);
        w.store.create_doc(&attached).unwrap();
        let mut sink = Recorder::default();

        assert_code(run(&w, "q", &mut sink), ErrorCode::DocNotFound);

        assert_eq!(w.model.requests().len(), 0);
        assert_eq!(sink.events, Vec::<String>::new());
        assert_eq!(w.store.recent_messages(C, 10).unwrap().len(), 0);
    }
}

#[test]
fn a_question_refused_for_its_attachment_is_not_counted_against_the_cap() {
    let w = world_with_chat(&[D]);
    w.store.create_doc(&doc(D, DocStatus::Processing)).unwrap();

    assert_code(
        run(&w, "q", &mut Recorder::default()),
        ErrorCode::DocNotFound,
    );

    // With a cap of 1, the day still has its one question left.
    w.store.admit_question(&utc_day(START_MS), 1).unwrap();
}

#[test]
fn offers_whole_docs_and_old_parts_by_their_original_pages() {
    let p2 = format!("{P}:p2");
    let w = world_with_chat(&[D, &p2]);
    w.add_doc(D, &["one", "two"]);
    let split = lexph_core::model::Doc {
        parts: vec![part(1), part(2)],
        title: "Big".into(),
        ..doc(P, DocStatus::Ready)
    };
    w.store.create_doc(&split).unwrap();
    let texts = vec!["page".to_owned(); 150];
    lexph_core::ports::PageStore::replace_pages(&w.store, P, &texts).unwrap();

    run(&w, "q", &mut Recorder::default()).unwrap();

    let attached = |doc_id: &str, title: &str, start_page, end_page| AttachedDoc {
        doc_id: doc_id.into(),
        title: title.into(),
        pages: PageRange {
            start_page,
            end_page,
        },
    };
    // Part 2 covers pages 101 to 200; the document has only 150.
    assert_eq!(
        w.model.requests()[0].docs,
        [
            attached(D, &format!("Doc {D}"), 1, 2),
            attached(P, "Big", 101, 150)
        ]
    );
}

#[test]
fn titles_the_chat_from_its_first_question_only_and_sends_history() {
    let w = world_with_chat(&[]);
    let long = "x".repeat(70);

    run(&w, &format!("  {long}  "), &mut Recorder::default()).unwrap();
    run(&w, "second", &mut Recorder::default()).unwrap();

    assert_eq!(w.store.get_chat(C).unwrap().value.title, "x".repeat(60));
    let turns = &w.model.requests()[1].turns;
    let turn = |role: Role, text: &str| ModelTurn {
        role,
        text: text.into(),
    };
    assert_eq!(turns.len(), 3);
    assert_eq!(turns[1], turn(Role::Assistant, "Answer."));
    assert_eq!(turns[2], turn(Role::User, "second"));
}
