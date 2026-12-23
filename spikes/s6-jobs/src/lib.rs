//! Spike S6 (the design track): can one bot run a main job, background tasks and quick
//! actions, each written on its own as a script, with something between them and the bot that
//! lets only one of them use its hands, its screen and its chat at a time?
//!
//! **Throwaway.** The scripts run in the real engine (`fleet-script`); the bot, its server and
//! time are simulated here. The answer is in `README.md`.
//!
//! - [`world`]: the bot, its inventory and a small fake server, a millisecond clock.
//! - [`arbiter`]: who has the bot. The thing this spike is about.
//! - [`scripts`]: the scripts in `scripts/`, with what each mode would declare.
//! - [`sim`]: the world and the arbiter together, moved on by hand.
//! - [`scenarios`]: the brief's nine cases, and a few the spike added.
//! - [`trace`], [`page`], [`numbers`]: what a run leaves behind, as a page and as tables.

pub mod arbiter;
pub mod limits;
pub mod numbers;
pub mod page;
pub mod scenarios;
pub mod scripts;
pub mod sim;
pub mod trace;
pub mod world;

use chrono::{DateTime, TimeDelta, Utc};

/// A moment or a length in a run, in milliseconds from its start.
pub type Ms = i64;

pub const SECOND: Ms = 1_000;
pub const MINUTE: Ms = 60 * SECOND;
pub const HOUR: Ms = 60 * MINUTE;

/// The moment `ms` after a run's start, as the engine takes it.
#[must_use]
pub fn at(ms: Ms) -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap() + TimeDelta::milliseconds(ms)
}

/// The engine's moment as milliseconds from a run's start.
#[must_use]
pub fn ms(moment: DateTime<Utc>) -> Ms {
    (moment - at(0)).num_milliseconds()
}

/// `ms` as a clock a person reads: `1:23:45.6`.
#[must_use]
pub fn clock(ms: Ms) -> String {
    let tenths = ms / 100;
    format!(
        "{}:{:02}:{:02}.{}",
        tenths / 36_000,
        tenths / 600 % 60,
        tenths / 10 % 60,
        tenths % 10
    )
}
