//! The program Claude Code starts for the tools (`lexph mcp <socket>`). It only copies lines
//! between Claude Code and the running app, so the search indexes are loaded once.

use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::Path;

/// The first argument that selects the shim.
pub const COMMAND: &str = "mcp";

fn copy_now(mut from: impl Read, mut to: impl Write) -> io::Result<()> {
    let mut buffer = [0; 8192];
    loop {
        let n = from.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        to.write_all(&buffer[..n])?;
        to.flush()?;
    }
}

/// Copies `input` to the app and the app's replies to `output`, until the app closes the socket.
/// The end of `input` closes the app's side.
///
/// # Errors
/// When the socket cannot be opened or a copy fails.
pub fn run(socket: &Path, input: impl Read + Send + 'static, output: impl Write) -> io::Result<()> {
    let app = UnixStream::connect(socket)?;
    let to_app = app.try_clone()?;
    std::thread::spawn(move || {
        let copied = copy_now(input, &to_app);
        to_app.shutdown(Shutdown::Write).and(copied)
    });
    copy_now(app, output)
}
