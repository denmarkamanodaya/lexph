//! `ClaudeCode` against the stand-in `claude` program: the port contracts, exactly how the child
//! is started, and every way an answer can be stopped.

// Test helpers outside #[test] fns: a failed setup must fail the test loudly.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use lexph_claude_code::{ClaudeCode, ClaudeCodeConfig};
use lexph_contracts::model_config::{Offered, answer_system_prompt, tools_for};
use lexph_core::domain::model_request::{AttachedDoc, ModelRequest, ModelTurn};
use lexph_core::domain::pages::PageRange;
use lexph_core::error::{AppError, AppResult, ErrorCode};
use lexph_core::model::Role;
use lexph_core::ports::{AnswerModel, ClaudeConnection, ClaudeStatus, NeverCancelled};
use lexph_testkit::claude::StandIn;
use lexph_testkit::contract::{
    FollowUpReply, RecordingHandler, answer_model_contract, assert_code,
    follow_up_suggester_contract, sample_request, sample_script,
};
use lexph_testkit::fakes::{CancelFlag, FixedClock, MemoryLogger, Step};
use lexph_testkit::world::START_MS;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::TempDir;

/// The adapter on whatever `claude` is in `dir`, with API keys in this process's environment.
fn adapter(dir: &Path, answer_timeout: Duration) -> ClaudeCode {
    let env = [
        ("HOME", dir.to_str().unwrap()),
        ("ANTHROPIC_API_KEY", "sk-ant-must-not-be-used"),
        ("CLAUDE_CODE_USE_BEDROCK", "1"),
    ];
    let config = ClaudeCodeConfig {
        candidates: vec![dir.join("nowhere/claude"), dir.join("claude")],
        env: env.map(|(n, v)| (n.into(), v.into())).to_vec(),
        shim: "/nonexistent/lexph".into(),
        temp_dir: dir.into(),
        answer_timeout,
        follow_up_timeout: Duration::from_secs(20),
        check_timeout: Duration::from_secs(20),
    };
    let clock = Box::new(FixedClock::at(START_MS));
    ClaudeCode::new(config, clock, Arc::new(MemoryLogger::default()))
}

/// A stand-in and the adapter that uses it.
fn installed() -> (TempDir, StandIn, ClaudeCode) {
    let dir = tempfile::tempdir().unwrap();
    let claude = StandIn::install(dir.path());
    let code = adapter(dir.path(), Duration::from_secs(20));
    (dir, claude, code)
}

fn ask(code: &ClaudeCode) -> (AppResult<()>, Vec<Step>) {
    let mut handler = RecordingHandler::default();
    let end = code.stream(&sample_request(), &mut handler, &NeverCancelled);
    (end.map(|_| ()), handler.seen)
}

fn started(source: &str) -> Value {
    json!({ "line": { "type": "system", "subtype": "init", "apiKeySource": source } })
}

/// Folders the adapter left behind.
fn leftovers(dir: &TempDir) -> usize {
    let names = std::fs::read_dir(dir.path()).unwrap();
    names
        .filter(|e| {
            let name = e.as_ref().unwrap().file_name();
            name.to_str().unwrap().starts_with("lexph-")
        })
        .count()
}

fn is_running(pid: &Value) -> bool {
    let check = Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status();
    check.unwrap().success()
}

#[test]
fn claude_code_keeps_the_answer_model_contract() {
    let dirs = RefCell::new(Vec::new());
    answer_model_contract(|script| {
        let (dir, claude, code) = installed();
        claude.play(script);
        dirs.borrow_mut().push(dir);
        code
    });
    assert!(dirs.borrow().iter().all(|d| leftovers(d) == 0));
}

#[test]
fn claude_code_keeps_the_follow_up_suggester_contract() {
    let dirs = RefCell::new(Vec::new());
    follow_up_suggester_contract(|reply| {
        let (dir, claude, code) = installed();
        let (failed, result) = match reply {
            FollowUpReply::Valid(q) => (false, json!({ "followUps": q }).to_string()),
            FollowUpReply::Garbled => (false, "Sure! Here are some".to_owned()),
            FollowUpReply::Failed => (true, r#"{"followUps":["x"]}"#.to_owned()),
        };
        // A structured reply really ends with stop_reason "tool_use".
        claude.play_steps(&[json!({ "line": {
            "type": "result", "is_error": failed, "stop_reason": "tool_use", "result": result,
            "usage": { "input_tokens": 9, "output_tokens": 3 }
        } })]);
        dirs.borrow_mut().push(dir);
        code
    });
}

#[test]
fn starts_claude_with_exactly_these_arguments_and_the_question_on_stdin() {
    let (_dir, claude, code) = installed();
    claude.play(&sample_script());

    ask(&code).0.unwrap();

    let run = claude.recorded("started");
    let argv = run["argv"].as_array().unwrap().iter();
    let argv: Vec<&str> = argv.map(|a| a.as_str().unwrap()).collect();
    let offered = Offered {
        statutes: true,
        ..Offered::default()
    };
    let config: Value = serde_json::from_str(argv[8]).unwrap();
    let server = &config["mcpServers"]["lexph"];
    assert_eq!(server["command"], "/nonexistent/lexph");
    assert_eq!(server["args"][0], "mcp");
    assert_eq!(
        [&argv[..8], &argv[9..]].concat(),
        [
            "-p",
            "--restricted",
            "--strict-mcp-config",
            "--no-session-persistence",
            "--disable-slash-commands",
            "--tools",
            "",
            "--mcp-config",
            "--allowedTools",
            "mcp__lexph__*",
            "--system-prompt",
            &answer_system_prompt(offered),
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--model",
            "claude-sonnet-5-5",
        ]
    );
    assert_eq!(run["stdin"], "q");
    let replies = claude.recorded("replies");
    assert_eq!(replies[1]["result"]["tools"], tools_for(offered));
}

#[test]
fn gives_the_child_no_key_and_an_empty_private_folder() {
    let (dir, claude, code) = installed();
    claude.play(&sample_script());

    ask(&code).0.unwrap();

    let run = claude.recorded("started");
    let env = run["env"].as_object().unwrap();
    assert_eq!(env["HOME"], dir.path().to_str().unwrap());
    let leaked = env
        .keys()
        .find(|k| k.starts_with("ANTHROPIC") || k.starts_with("CLAUDE"));
    assert_eq!(leaked, None);
    assert!(run["cwd"].as_str().unwrap().ends_with("/cwd"));
}

#[test]
fn sends_the_earlier_conversation_and_the_document_names_before_the_question() {
    let (_dir, claude, code) = installed();
    claude.play_steps(&[json!({ "line": { "type": "result", "is_error": false } })]);
    let turn = |role, text: &str| ModelTurn {
        role,
        text: text.into(),
    };
    let request = ModelRequest {
        turns: vec![
            turn(Role::User, "First?"),
            turn(Role::Assistant, "Yes [1]."),
            turn(Role::User, "And now?"),
        ],
        docs: vec![AttachedDoc {
            doc_id: "x".into(),
            title: "People v. Cruz".into(),
            pages: PageRange {
                start_page: 1,
                end_page: 12,
            },
        }],
        ..sample_request()
    };

    let mut handler = RecordingHandler::default();
    code.stream(&request, &mut handler, &NeverCancelled)
        .unwrap();

    assert_eq!(
        claude.recorded("started")["stdin"],
        "<earlier_conversation>\n<user>\nFirst?\n</user>\n<assistant>\nYes [1].\n</assistant>\n\
         </earlier_conversation>\n\n<attached_documents>\nD1: People v. Cruz (pages 1 to 12)\n\
         </attached_documents>\n\nAnd now?"
    );
}

#[test]
fn stops_a_run_that_reports_an_api_key_before_any_text() {
    let (_dir, claude, code) = installed();
    claude.play_steps(&[
        started("ANTHROPIC_API_KEY"),
        json!({ "text": "billed" }),
        json!({ "line": { "type": "result", "is_error": false } }),
    ]);

    let (end, seen) = ask(&code);

    assert_code(end, ErrorCode::ClaudeKeyLogin);
    assert_eq!(seen, vec![]);
}

#[test]
fn a_cancel_kills_the_child_and_cleans_up() {
    let (dir, claude, code) = installed();
    claude.play_steps(&[started("none"), json!({ "sleep": 60 })]);
    let cancel = CancelFlag::default();
    let begin = Instant::now();

    let end = std::thread::scope(|s| {
        s.spawn(|| {
            while !claude.has_recorded("started") {
                std::thread::sleep(Duration::from_millis(20));
            }
            cancel.cancel();
        });
        let mut handler = RecordingHandler::default();
        code.stream(&sample_request(), &mut handler, &cancel)
    });

    assert_code(end, ErrorCode::UpstreamUnavailable);
    // Well before the answer timeout, which would also stop the child.
    assert!(begin.elapsed() < Duration::from_secs(8));
    assert!(!is_running(&claude.recorded("started")["pid"]));
    assert_eq!(leftovers(&dir), 0);
}

#[test]
fn an_answer_that_takes_too_long_is_stopped() {
    let (dir, claude, _) = installed();
    claude.play_steps(&[started("none"), json!({ "sleep": 60 })]);
    let code = adapter(dir.path(), Duration::from_secs(2));
    let begin = Instant::now();

    let (end, _) = ask(&code);

    assert_code(end, ErrorCode::UpstreamUnavailable);
    assert!(begin.elapsed() < Duration::from_secs(20));
    assert!(!is_running(&claude.recorded("started")["pid"]));
}

#[test]
fn a_used_up_plan_says_when_to_try_again() {
    let (_dir, claude, code) = installed();
    let resets_at = START_MS / 1000 + 5400;
    let failed = json!({ "line": { "type": "result", "is_error": true, "api_error_status": 429 } });
    let limit = json!({ "line": {
        "type": "rate_limit_event",
        "rate_limit_info": { "status": "rejected", "resetsAt": resets_at }
    } });

    claude.play_steps(&[limit, failed.clone()]);
    let known = ask(&code).0.unwrap_err();
    claude.play_steps(&[failed]);
    let unknown = ask(&code).0.unwrap_err();

    let wait = |e: &AppError| (e.code, e.retry_after_seconds);
    assert_eq!(wait(&known), (ErrorCode::PlanLimitReached, Some(5400)));
    assert_eq!(wait(&unknown), (ErrorCode::PlanLimitReached, None));
}

#[test]
fn a_run_that_ends_early_or_reports_an_expired_sign_in_fails_with_its_own_code() {
    let (_dir, claude, code) = installed();

    claude.play_steps(&[started("none"), json!({ "text": "Part" })]);
    assert_code(ask(&code).0, ErrorCode::UpstreamUnavailable);

    let expired = json!({ "type": "result", "is_error": true, "api_error_status": 401 });
    claude.play_steps(&[json!({ "line": expired })]);
    assert_code(ask(&code).0, ErrorCode::ClaudeNotSignedIn);
}

#[test]
fn reports_the_connection_and_needs_an_installed_claude() {
    let (_dir, claude, code) = installed();
    assert_eq!(code.status(), ClaudeStatus::Ready);

    claude.auth(&json!({ "loggedIn": true, "authMethod": "api_key" }));
    assert_eq!(code.status(), ClaudeStatus::KeyLogin);

    std::fs::remove_file(claude.program()).unwrap();
    assert_eq!(code.status(), ClaudeStatus::NotInstalled);
    assert_code(ask(&code).0, ErrorCode::ClaudeNotInstalled);
}

#[test]
fn the_shim_carries_lines_both_ways_until_the_app_hangs_up() {
    use std::io::{BufRead, BufReader, Write};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let app = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        stream.write_all(b"reply\n").unwrap();
        line
    });
    let mut printed = Vec::new();

    lexph_claude_code::shim::run(&path, &b"request\n"[..], &mut printed).unwrap();

    assert_eq!(app.join().unwrap(), "request\n");
    assert_eq!(printed, b"reply\n");
}
