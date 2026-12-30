//! From azalea's events to [`SessionEvent`](fleet_core::mc::SessionEvent)s
//! (Plan.md P3.5; ADR-0008 §4–7, ADR-0010, ADR-0011).
//!
//! - `map` turns each azalea `Event` into what it means for the session, with
//!   pure functions: chat goes through the core sanitizer, with a sender only
//!   from player packets; kick reasons go through the core classifier input.
//! - `bridge` is the bounded queue between the host thread and the bot's
//!   actor. It keeps ADR-0010's contract: only chat is dropped (and counted),
//!   `Joined` is the first spawn, a death before it is held, a death is
//!   reported once until a confirmed respawn, and the first terminal event
//!   wins. [`McEvents`] is its consumer side.
//! - `respawn` reads the bot's deaths inside the frame, and confirms a
//!   respawn the session asked for once a Respawn removed the bot's `Dead`
//!   and the client loaded again (ADR-0020, S22, S27).
//! - `kick` tells the bridge of a kick azalea couldn't read, so the closed
//!   connection after it ends the session as one (ADR-0062).
//! - `liveness` holds the session's tick and packet stamps. Ticks and received
//!   packets only stamp liveness; they're never queued.
//! - `render` turns server text into plain text within a fixed budget, since
//!   azalea's own rendering of nested translations grows exponentially.

mod bridge;
mod kick;
mod liveness;
mod map;
#[cfg(test)]
mod pins;
mod render;
mod respawn;

pub use bridge::McEvents;
pub(crate) use bridge::{
    BridgeControl, EventCounters, EventSink, MenuReport, Phase, WorldPacket, bridge,
};
pub(crate) use kick::UnreadKickPlugin;
pub(crate) use liveness::{LivenessStamps, PacketLivenessPlugin};
pub(crate) use map::Terminal;
#[cfg(any(test, feature = "fuzzing"))]
pub(crate) use map::map_event;
pub(crate) use render::render_within;
pub(crate) use respawn::RespawnWatchPlugin;
