//! The translator's keeper: the image's main process (ADR-0067, part A). It makes the translator's folder
//! ready, starts `ViaProxy` and reads all it writes, of which nothing leaves the container but a few lines
//! of the keeper's own and counts ([`say`], [`lines`]). It's also the image's health check ([`health`]).
//!
//! - `afkfleet-translator run <program> [args…]`: runs the translator until it ends, with its exit code.
//! - `afkfleet-translator healthcheck <address:port>`: exits 0 when it takes connections, else 1.
//!
//! It catches no signal, for which it would need `unsafe` or a library: the image's stop signal is one
//! that needs no catching, and the translator keeps nothing that a stop could lose.

mod health;
mod kinds;
mod lines;
mod run;
mod say;
mod tally;

use std::ffi::OsString;
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Command, ExitCode};

use crate::lines::Level;
use crate::say::Said;

/// The exit code for arguments it doesn't know.
const USAGE: u8 = 2;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let code = match (args.next(), args.next()) {
        (Some(verb), Some(program)) if verb == "run" => translate(&program, args),
        (Some(verb), Some(address)) if verb == "healthcheck" => check(&address),
        _ => fail(
            "usage: run <program> [args], or healthcheck <address:port>",
            USAGE,
        ),
    };
    ExitCode::from(code)
}

/// Runs the translator, and answers its exit code.
fn translate(program: &OsString, args: impl Iterator<Item = OsString>) -> u8 {
    let folder = Path::new(run::FOLDER);
    if run::prepare(Path::new(run::HOME), folder).is_err() {
        return fail("the translator's folder can't be made ready", 1);
    }
    let mut command = Command::new(program);
    command.args(args).current_dir(folder);
    run::run(&mut command, &mut io::stdout())
        .unwrap_or_else(|_| fail("the translator can't be started or read", 1))
}

/// Answers 0 when the translator at `address` takes connections.
fn check(address: &OsString) -> u8 {
    let Some(address) = address
        .to_str()
        .and_then(|address| address.parse::<SocketAddr>().ok())
    else {
        return fail("healthcheck takes an address and a port", USAGE);
    };
    match health::knock(address) {
        Ok(()) => 0,
        Err(_) => fail("the translator takes no connection", 1),
    }
}

/// Says why, and answers `code`. Where even that can't be written, the code has to do.
fn fail(why: &'static str, code: u8) -> u8 {
    let _ = Said::text(Level::Error, why).to(&mut io::stdout());
    code
}
