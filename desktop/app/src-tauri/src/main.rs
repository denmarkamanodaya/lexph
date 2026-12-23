//! `LexPH` desktop entry point: the app, or the tool shim when Claude Code starts this program as
//! `lexph mcp <socket>`.

use lexph_claude_code::shim;
use std::io::Write;
use std::path::Path;

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let outcome = match args.as_slice() {
        [command, socket] if command == shim::COMMAND => {
            shim::run(Path::new(socket), std::io::stdin(), std::io::stdout())
                .map_err(|e| e.to_string())
        }
        _ => lexph_app::run().map_err(|e| e.to_string()),
    };
    if let Err(e) = outcome {
        let _ = writeln!(std::io::stderr(), "LexPH could not start: {e}");
        std::process::exit(1);
    }
}
