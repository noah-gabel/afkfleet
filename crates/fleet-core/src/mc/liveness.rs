//! [`Liveness`]: when a session last showed signs of life.

use std::time::Instant;

/// When a session last ticked, was last in a world and last heard from the
/// server (ADR-0008 §4–5; ADR-0010).
///
/// The session sets the stamps when it's created, so they're never empty,
/// and updates them in place instead of queueing an event for every tick or
/// packet. [`SessionHandle::liveness`](super::SessionHandle::liveness) reads
/// them. They're monotonic [`Instant`]s, never stored or sent, so a wall-clock
/// step can't trip every bot's watchdog at once.
///
/// The watchdog (P4.6) compares them against its timeouts while the bot is
/// online:
/// - no tick for `watchdog_timeout`: the session hung
///   ([`BotEvent::WatchdogTimeout`](crate::bot::BotEvent::WatchdogTimeout)).
///   Ticks are client-side: they keep going whatever the server does, also
///   while it keeps the bot out of any world.
/// - ticks for `packet_liveness_timeout` without a packet: the server froze or
///   the link died ([`DisconnectReason::LivenessTimeout`]).
/// - ticks for `watchdog_timeout` outside any world: the server took the bot
///   out of its world and gave it no other ([`DisconnectReason::LivenessTimeout`]).
///
/// [`DisconnectReason::LivenessTimeout`]: crate::disconnect::DisconnectReason::LivenessTimeout
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Liveness {
    /// When the session last ran a game tick (20 a second while it's
    /// healthy).
    pub last_tick: Instant,
    /// When the session last ran a game tick with the bot in a world, so at
    /// most as late as `last_tick`.
    pub last_in_world: Instant,
    /// When the session last received a packet from the server, such as a
    /// `KeepAlive` (about every 15 s).
    pub last_packet: Instant,
}
