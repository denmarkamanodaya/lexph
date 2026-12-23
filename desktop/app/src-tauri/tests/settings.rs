//! The settings commands end to end on a real composition (a fake Claude Code): the connection
//! status, the `aiReady` flag, ask without a ready connection, and the daily limit setting.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use lexph_app::commands::viewer::external_url;
use lexph_app::commands::{ask, chats, session, settings};
use lexph_core::domain::model_request::FollowUps;
use lexph_core::error::{AppError, ErrorCode};
use lexph_core::ports::ClaudeStatus;
use lexph_testkit::fakes::Script;
use serde_json::{Value, json};
use support::TestApp;

fn wire<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

fn new_chat(app: &TestApp) -> String {
    chats::create(&app.core, None).unwrap().chat.summary.id
}

fn ai_ready(app: &TestApp) -> Value {
    wire(&session::config(&app.core).unwrap())["features"]["aiReady"].clone()
}

#[test]
fn reports_each_state_of_the_connection_and_offers_ai_only_when_ready() {
    let app = TestApp::new();
    let states = [
        (ClaudeStatus::Ready, "ready"),
        (ClaudeStatus::NotInstalled, "not_installed"),
        (ClaudeStatus::NotSignedIn, "not_signed_in"),
        (ClaudeStatus::KeyLogin, "api_key"),
        (ClaudeStatus::Unavailable, "unavailable"),
    ];

    for (state, name) in states {
        app.connection.set(state);
        let reported = wire(&settings::claude_status(&app.core).unwrap());
        assert_eq!(reported, json!({ "status": name }));
        assert_eq!(ai_ready(&app), json!(name == "ready"));
    }
}

#[test]
fn ask_is_refused_with_no_events_when_claude_code_is_signed_in_with_a_key() {
    let app = TestApp::new();
    let chat = new_chat(&app);
    app.connection.set(ClaudeStatus::KeyLogin);

    let refused = ask::ask_now(&app.core, &chat, ("q", None), &mut |_| {
        panic!("no event is sent")
    });

    assert_eq!(refused.unwrap_err().code, "CLAUDE_KEY_LOGIN");
}

#[test]
fn the_daily_limit_setting_changes_what_config_reports() {
    let app = TestApp::new();

    let before = wire(&settings::settings(&app.core).unwrap());
    let after = wire(&settings::update(&app.core, 7).unwrap());
    let refused = settings::update(&app.core, 0).unwrap_err();

    assert_eq!(before, json!({ "dailyQuestionCap": 100 }));
    assert_eq!(after, json!({ "dailyQuestionCap": 7 }));
    assert_eq!(refused.code, "VALIDATION_FAILED");
    assert_eq!(
        wire(&session::config(&app.core).unwrap())["dailyQuestionCap"],
        json!(7)
    );
}

#[test]
fn only_the_listed_hosts_open_in_the_browser() {
    let credit = "https://huggingface.co/datasets/mongramosjr/philippine-omnicorpus";

    assert_eq!(external_url(credit).unwrap(), credit);
    assert!(external_url("https://evil.example/huggingface.co").is_err());
    assert!(external_url("https://console.anthropic.com/settings/keys").is_err());
}

#[test]
fn a_used_up_plan_reaches_the_web_as_an_error_event_with_its_wait() {
    let limit = AppError::new(ErrorCode::PlanLimitReached, "no usage left").with_retry_after(5400);
    let script = Script {
        steps: vec![],
        end: Err(limit),
    };
    let app = TestApp::answering(script, FollowUps::default());
    let chat = new_chat(&app);
    let mut events = Vec::new();

    ask::ask_now(&app.core, &chat, ("q", None), &mut |e| {
        events.push(wire(&e));
        true
    })
    .unwrap();

    let last = events.last().unwrap();
    assert_eq!(last["event"], json!("error"));
    assert_eq!(last["data"]["error"]["code"], json!("PLAN_LIMIT_REACHED"));
    assert_eq!(last["data"]["error"]["retryAfter"], json!(5400));
}
