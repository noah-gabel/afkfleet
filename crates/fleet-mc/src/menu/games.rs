//! [`Games`]: which of a session's games the bot is in (Plan.md P18.37;
//! ADR-0065's amendment).
//!
//! A proxy keeps the bot's connection as it moves the bot to another of its
//! servers. What the bot was asked to do on the last server isn't for the next
//! one: it would run a line that still waits with an item of its own. So a call
//! of the session's that may wait notes the game it was asked for in, or is
//! handed the one its mode saw, and its job on the host thread does nothing in
//! another. What goes on by itself after its job is over, a search for a minecart,
//! keeps the game with it and ends in another one.
//!
//! The host thread counts, as it reads the server's packets, and the session's
//! callers read the count from their own threads, without a job. A call made in
//! the very moment a move begins belongs to either game.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use azalea::ecs as bevy_ecs;
use azalea::ecs::resource::Resource;
use fleet_core::mc::Game;

/// Counts the games of a session. A clone counts the same ones.
#[derive(Resource, Debug, Clone, Default)]
pub(crate) struct Games(Arc<AtomicU32>);

impl Games {
    /// The game the bot is in; from the start of a configuration on, the one
    /// behind it.
    #[must_use]
    pub(crate) fn now(&self) -> Game {
        Game::new(self.0.load(Ordering::Acquire))
    }

    /// The game is over, and what's asked for from now on is for the next.
    pub(crate) fn next(&self) {
        // It wraps around after 2³² moves of one session.
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}
