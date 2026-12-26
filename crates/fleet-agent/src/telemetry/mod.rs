//! Logging: fleet-startup's log layer and panic hook, with azalea's rules on
//! top (Plan.md P5.2, ADR-0014, ADR-0015).
//!
//! - **JSON** (the default) writes one object per line, with the event's
//!   fields at the top level next to `timestamp`, `level`, `target`, `span`
//!   and `spans`. **Pretty** writes one human-readable line per event,
//!   colored only on a terminal. Both go to stdout.
//! - **The filter** is the operator's `[log] filter`, with azalea's rules on
//!   top (ADR-0011; Plan.md P18.33):
//!   - none of azalea's own lines are written, at any level, unless a
//!     directive names their target: they can carry a server's text, a kick's
//!     text and the bot's own chat or command, of any length, and nothing
//!     bounds how many there are (`filter`)
//!   - `azalea_auth` never logs below `info`, because its `trace` lines hold
//!     the chat-signing private key, nor do tungstenite's targets
//!     (fleet-startup applies these)
//!   - panic reports always get through (fleet-startup too)
//! - **What's held back is counted** ([`HeldLines`]): from `warn` up, the log
//!   says at `info` where azalea wrote a line and how many there were, at most
//!   once a minute for each place, and never what one said.
//! - **The panic hook** replaces the default one and logs one `error` event
//!   with the location, the thread and the payload. The payload is untrusted
//!   text, so it's sanitized into one line and capped.
//! - `log` records (reqwest, rustls, hickory) are bridged into `tracing` and
//!   filtered by their own targets.

mod filter;
mod held;

#[cfg(test)]
pub(crate) mod capture;

use tracing::Subscriber;
use tracing_subscriber::Layer;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::registry::LookupSpan;

use crate::config::LogConfig;
use filter::AzaleaRules;

pub use fleet_startup::telemetry::{LogOutput, PANIC_TARGET, TelemetryError};
pub use held::HeldLines;

/// The agent's log layer, writing to `writer`: JSON or pretty lines, with the
/// filter that `[log] filter` and azalea's rules make (see
/// [`telemetry`](crate::telemetry)). `ansi` turns on colors for the pretty
/// format; [`init`] passes whether stdout is a terminal.
#[must_use]
pub fn layer<S, W>(config: &LogConfig, ansi: bool, writer: W) -> Box<dyn Layer<S> + Send + Sync>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    fleet_startup::telemetry::layer_with(config, &AzaleaRules, ansi, writer)
}

/// Sets up logging for the whole process: installs the global subscriber
/// with [`layer`] on stdout and the `log` bridge, warns once if the filter
/// names an azalea target, and installs the panic hook. Returns the count of
/// azalea's lines the log holds back from here on, whose lines the caller has
/// written ([`HeldLines::report_during`], [`HeldLines::write_left`]).
///
/// # Errors
/// [`TelemetryError::AlreadyInstalled`] if a global subscriber or logger is
/// already installed.
pub fn init(config: &LogConfig) -> Result<HeldLines, TelemetryError> {
    init_on(config, LogOutput::Stdout)
}

/// [`init`] on `output`: `enroll` logs to stderr, since its stdout carries
/// its result.
///
/// # Errors
/// [`TelemetryError::AlreadyInstalled`] if a global subscriber or logger is
/// already installed.
pub fn init_on(config: &LogConfig, output: LogOutput) -> Result<HeldLines, TelemetryError> {
    let held = HeldLines::default();
    let counting = held.layer(&config.filter);
    fleet_startup::telemetry::init_beside(config, &AzaleaRules, output, counting)?;
    Ok(held)
}
