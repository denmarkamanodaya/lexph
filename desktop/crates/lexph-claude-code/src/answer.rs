//! `AnswerModel`: one `claude -p` run per question. This thread owns the child; a reader thread
//! sends it the output lines and the socket threads send it the tool requests, so text and tool
//! calls reach the handler one at a time.

use crate::command::{Running, model_args};
use crate::mcp::{SERVER_NAME, respond};
use crate::prompt::user_prompt;
use crate::run_dir::RunDir;
use crate::socket::{Request, ToolSocket};
use crate::stream::{Finished, StreamLine, read_line};
use crate::{ClaudeCode, shim, unavailable};
use lexph_contracts::model_config::{Offered, answer_system_prompt, tools_for};
use lexph_core::domain::model_request::{AnswerEnd, ModelRequest};
use lexph_core::error::{AppError, AppResult, ErrorCode};
use lexph_core::ports::{AnswerHandler, AnswerModel, CancelSignal};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// How often a waiting answer looks at its cancel signal.
const POLL: Duration = Duration::from_millis(50);

/// HTTP statuses of a refused model call.
const UNAUTHORIZED: i64 = 401;
const TOO_MANY_REQUESTS: i64 = 429;

enum Incoming {
    Line(String),
    Tool(Request),
    /// The child closed its output.
    Ended,
}

/// The answer while it runs.
struct Progress<'a> {
    handler: &'a mut dyn AnswerHandler,
    tools: Value,
    has_text: bool,
    /// A new message began after some text: the next text starts a new paragraph.
    breaks: bool,
    limit: Option<AppError>,
}

impl ClaudeCode {
    fn start_answer(
        &self,
        request: &ModelRequest,
        dir: &RunDir,
        offered: Offered,
    ) -> AppResult<Running> {
        let server = json!({
            "command": self.config.shim,
            "args": [shim::COMMAND, dir.socket()]
        });
        let servers = json!({ "mcpServers": { SERVER_NAME: server } }).to_string();
        let allowed = format!("mcp__{SERVER_NAME}__*");
        let system = answer_system_prompt(offered);
        let args = model_args(&[
            "--mcp-config",
            &servers,
            "--allowedTools",
            &allowed,
            "--system-prompt",
            &system,
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--model",
            &request.model,
        ]);
        self.start(dir, &args, user_prompt(request))
    }

    fn plan_limit(&self, resets_at: Option<i64>) -> AppError {
        let error = AppError::new(
            ErrorCode::PlanLimitReached,
            "the Claude plan has no usage left for now",
        );
        let now = self.clock.now_ms() / 1000;
        let wait = resets_at.and_then(|at| u64::try_from(at - now).ok());
        match wait {
            Some(seconds) => error.with_retry_after(seconds),
            None => error,
        }
    }

    fn end_of(&self, finished: Finished, limit: Option<AppError>) -> AppResult<AnswerEnd> {
        if !finished.failed {
            return Ok(AnswerEnd {
                usage: finished.usage,
                stop_reason: finished.stop_reason,
            });
        }
        Err(match (limit, finished.http_status) {
            (Some(limit), _) => limit,
            (None, Some(TOO_MANY_REQUESTS)) => self.plan_limit(None),
            (None, Some(UNAUTHORIZED)) => AppError::new(
                ErrorCode::ClaudeNotSignedIn,
                "the Claude sign-in has expired",
            ),
            (None, _) => unavailable("Claude Code reported a failure"),
        })
    }

    /// Handles one output line; the end of the answer once it is known.
    fn take_line(&self, line: &str, progress: &mut Progress<'_>) -> Option<AppResult<AnswerEnd>> {
        match read_line(line) {
            StreamLine::Started { uses_key: true } => {
                return Some(Err(AppError::new(
                    ErrorCode::ClaudeKeyLogin,
                    "Claude Code would use an API key; the answer was stopped",
                )));
            }
            StreamLine::Message => progress.breaks = progress.has_text,
            StreamLine::Text(text) if !text.is_empty() => {
                if std::mem::take(&mut progress.breaks) {
                    progress.handler.text("\n\n");
                }
                progress.has_text = true;
                progress.handler.text(&text);
            }
            StreamLine::PlanLimit { resets_at } => {
                progress.limit = Some(self.plan_limit(resets_at));
            }
            StreamLine::Finished(finished) => {
                return Some(self.end_of(finished, progress.limit.take()));
            }
            StreamLine::Started { .. } | StreamLine::Text(_) | StreamLine::Other => {}
        }
        None
    }

    fn drive(
        &self,
        incoming: &Receiver<Incoming>,
        progress: &mut Progress<'_>,
        cancel: &dyn CancelSignal,
    ) -> AppResult<AnswerEnd> {
        let deadline = Instant::now() + self.config.answer_timeout;
        loop {
            if cancel.is_cancelled() {
                return Err(unavailable("the answer was cancelled"));
            }
            if Instant::now() >= deadline {
                return Err(unavailable("the answer took too long"));
            }
            match incoming.recv_timeout(POLL) {
                Ok(Incoming::Line(line)) => {
                    if let Some(end) = self.take_line(&line, progress) {
                        return end;
                    }
                }
                Ok(Incoming::Tool(request)) => {
                    let handler = &mut *progress.handler;
                    let mut call = |input: &_| handler.call(input);
                    let reply = respond(&request.line, &progress.tools, &mut call);
                    // Recovery: a connection that closed meanwhile needs no reply.
                    let _sent = request.reply.send(reply);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Incoming::Ended) | Err(RecvTimeoutError::Disconnected) => {
                    let ended = || unavailable("Claude Code ended before its answer did");
                    return Err(progress.limit.take().unwrap_or_else(ended));
                }
            }
        }
    }
}

/// Sends the child's output lines, then `Ended`, to `to`.
fn read_output(child: &mut Running, to: Sender<Incoming>) -> AppResult<()> {
    let output = child.output()?;
    std::thread::spawn(move || {
        let lines = BufReader::new(output).lines().map_while(Result::ok);
        for line in lines.map(Incoming::Line).chain([Incoming::Ended]) {
            if to.send(line).is_err() {
                return;
            }
        }
    });
    Ok(())
}

impl AnswerModel for ClaudeCode {
    fn stream(
        &self,
        request: &ModelRequest,
        handler: &mut dyn AnswerHandler,
        cancel: &dyn CancelSignal,
    ) -> AppResult<AnswerEnd> {
        if cancel.is_cancelled() {
            return Err(unavailable("the answer was cancelled"));
        }
        let offered = Offered {
            statutes: request.statutes_on,
            cases: request.cases_on,
            documents: !request.docs.is_empty(),
        };
        let dir = self.run_dir()?;
        let (send, incoming) = mpsc::channel();
        let to_answer = send.clone();
        let _socket = ToolSocket::listen(&dir.socket(), move |request| {
            to_answer.send(Incoming::Tool(request)).is_ok()
        })?;
        let mut child = self.start_answer(request, &dir, offered)?;
        read_output(&mut child, send)?;
        let mut progress = Progress {
            handler,
            tools: tools_for(offered),
            has_text: false,
            breaks: false,
            limit: None,
        };
        self.drive(&incoming, &mut progress, cancel)
    }
}
