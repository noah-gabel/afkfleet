//! [`ViewAsk`]: what whoever watches a bot asks its session for.

use super::{Radius, Ticket};

/// What became of a [`Draft`](super::Draft).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It went out.
    Sent,
    /// It didn't, and never will.
    Lost,
}

/// One look around a bot, for whoever watches it: what became of the messages before, and the
/// next one is wanted.
///
/// A session keeps an [`Encoder`](super::Encoder) for the watch it was asked for last, as long as
/// it's asked again and again, and nothing at all for a bot that nobody watches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewAsk {
    /// The watch's number, drawn at random: its first picture's number comes from it. Under
    /// another one than before the session begins with a new encoder, and what the last one made
    /// is void. For whoever can't say any more what became of a message.
    pub watch: u64,
    /// How many chunks to show.
    pub radius: Radius,
    /// Whether somebody needs a picture from its beginning
    /// ([`Encoder::begin_anew`](super::Encoder::begin_anew)).
    pub anew: bool,
    /// What became of the messages since the last ask. More of one watch than
    /// [`MAX_IN_FLIGHT`](super::caps::MAX_IN_FLIGHT) there can't be.
    pub fates: Vec<(Ticket, Fate)>,
}
