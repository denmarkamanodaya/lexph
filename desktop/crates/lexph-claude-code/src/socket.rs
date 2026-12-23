//! The private socket the shim connects to. Every request line is handed to the thread that runs
//! the answer, and its reply goes back on the same connection.

use crate::local;
use lexph_core::error::AppResult;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};

/// One request line and where its reply goes (`None`: no reply).
pub(crate) struct Request {
    pub(crate) line: String,
    pub(crate) reply: Sender<Option<String>>,
}

/// The listening socket; dropping it stops the listener.
pub(crate) struct ToolSocket {
    path: PathBuf,
    closed: Arc<AtomicBool>,
}

impl ToolSocket {
    /// Listens at `path` and passes every request line to `deliver`, which returns false when
    /// nobody is left to answer.
    pub(crate) fn listen(
        path: &Path,
        deliver: impl Fn(Request) -> bool + Clone + Send + 'static,
    ) -> AppResult<Self> {
        let listener = UnixListener::bind(path).map_err(|e| local("tool socket", &e))?;
        let closed = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&closed);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                if let Ok(stream) = stream {
                    let deliver = deliver.clone();
                    std::thread::spawn(move || serve(&stream, &deliver));
                }
            }
        });
        Ok(Self {
            path: path.to_owned(),
            closed,
        })
    }
}

impl Drop for ToolSocket {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
        // Wakes the listener so that it sees the flag. Recovery: if this fails, the listener has
        // already ended.
        let _woken = UnixStream::connect(&self.path);
    }
}

/// Answers the lines of one connection, in order, until either side ends.
fn serve(stream: &UnixStream, deliver: &impl Fn(Request) -> bool) {
    let mut out = stream;
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        let (reply, answered) = mpsc::channel();
        if !deliver(Request { line, reply }) {
            return;
        }
        let sent = match answered.recv() {
            Ok(Some(text)) => writeln!(out, "{text}"),
            Ok(None) => Ok(()),
            Err(_) => return,
        };
        if sent.is_err() {
            return;
        }
    }
}
