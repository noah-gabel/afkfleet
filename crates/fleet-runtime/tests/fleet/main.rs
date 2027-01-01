//! Component tests for the fleet (Plan.md P4.7–P4.9; ADR-0013): its supervisor
//! and the `Fleet` handle, against fleet-testkit's fakes on paused time.
//!
//! - `chaos` is the chaos property test (P4.8), with `credentials`, whose
//!   session credentials fail per bot on cue.
//! - `facts` holds the scenarios of a watch of a bot's live facts (P18.7).
//! - `hangs` holds those of what's noted of hangs over a fleet's end (P18.49).
//! - `harness` holds what the test files share: values, paused-time helpers
//!   and the fleet under test.
//! - `panicky` wraps the fake connector so connects or sessions panic on
//!   cue, as a bug in the ports would; the fakes stay panic-free.
//! - `recorder` is a `metrics` recorder a test installs on its own thread.
//! - `supervisor` holds the supervisor's scenarios, and `metrics` those of
//!   the runtime's metrics (P4.9).
//! - `scripted` holds a scripted mode's: the script runner in the bot's own
//!   actor (P15.16 to P15.18, P15.33), and `screens` those of a server's
//!   screen and a script that has no hook for it (ADR-0061).
//! - `view` holds those of a watch of a bot's live view (P18.9).
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions would count as library code.
#![cfg(test)]

#[path = "../common/bedrock.rs"]
mod bedrock;
mod chaos;
#[path = "../common/mod.rs"]
mod common;
mod credentials;
mod facts;
mod hangs;
mod harness;
mod look;
mod metrics;
mod panicky;
mod recorder;
mod screens;
mod scripted;
mod supervisor;
mod view;
