//! A gate's numbers (ADR-0073). Every label is fixed: no name, no address.
//!
//! They're registered where the gates are built, so an agent without a
//! translator has none of them.

use metrics::{counter, describe_counter, describe_gauge, gauge};
use tokio::sync::watch;

use super::error::GateEnd;

/// The gates open now.
const OPEN: &str = "afkfleet_gates";
/// The gates that ended, by reason.
const ENDS: &str = "afkfleet_gate_ends_total";
/// Addresses that servers named and no bot may dial.
const REFUSED: &str = "afkfleet_gate_refused_addresses_total";
/// Datagrams that weren't passed on, by the side they came from.
const DROPPED: &str = "afkfleet_gate_dropped_datagrams_total";

/// Which side of a relay a datagram came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    /// The translator's.
    Translator,
    /// The server's.
    Server,
}

impl Side {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Translator => "translator",
            Self::Server => "server",
        }
    }
}

/// Describes the metrics and registers each at 0.
pub(super) fn register() {
    describe_gauge!(
        OPEN,
        "Bedrock bots' gates to their servers that are open now."
    );
    describe_counter!(ENDS, "Gates that ended, by reason.");
    describe_counter!(
        REFUSED,
        "Addresses that Bedrock servers named in their answers and no bot may dial."
    );
    describe_counter!(
        DROPPED,
        "Datagrams a gate didn't pass on, by the side they came from: too large, from another sender, or not the first thing a silent peer may get."
    );
    gauge!(OPEN).set(0.0);
    for reason in GateEnd::REASONS {
        counter!(ENDS, "reason" => reason).absolute(0);
    }
    counter!(REFUSED).absolute(0);
    for side in [Side::Translator, Side::Server] {
        counter!(DROPPED, "side" => side.as_str()).absolute(0);
    }
}

/// Counts addresses an answer named that are refused.
pub(super) fn refused(addresses: usize) {
    counter!(REFUSED).increment(u64::try_from(addresses).unwrap_or(u64::MAX));
}

/// Counts a datagram that isn't passed on.
pub(super) fn dropped(side: Side) {
    counter!(DROPPED, "side" => side.as_str()).increment(1);
}

/// One open gate, counted from its making to its drop, however it ends.
#[derive(Debug)]
pub(super) struct Counted {
    end: watch::Receiver<Option<GateEnd>>,
}

impl Counted {
    /// Counts a gate whose end `end` will hold.
    pub(super) fn new(end: watch::Receiver<Option<GateEnd>>) -> Self {
        gauge!(OPEN).increment(1.0);
        Self { end }
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        gauge!(OPEN).decrement(1.0);
        // Dropped before it ended: its bot's session was over.
        let end = (*self.end.borrow()).unwrap_or(GateEnd::Stopped);
        counter!(ENDS, "reason" => end.as_str()).increment(1);
    }
}
