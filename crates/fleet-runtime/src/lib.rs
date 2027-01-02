//! The bot runtime of afkfleet (Plan.md Phase 4; ADR-0013).
//!
//! Every bot runs as one actor, a tokio task that feeds commands, session
//! events and timers to `fleet_core::bot::transition` and executes the effects
//! it returns. A supervisor owns the actors and restarts one that panics, and
//! a `Fleet` handle is the runtime's API. The runtime is generic over the
//! fleet-core ports, so it never sees azalea: tests drive it with
//! fleet-testkit's fakes on paused time, and the agent wires in fleet-mc.
//!
//! The runtime never reads the wall clock or the OS's randomness. Its caller
//! passes in a wall-clock anchor and a seed, and all time goes through tokio's
//! clock, so paused-time tests control everything (ADR-0013). How long a
//! script's hook ran is read from a stopwatch its caller passes in too
//! (ADR-0040's amendment).
//!
//! - [`OfflineCredentials`] is the standalone agent's session-credential
//!   provider: offline accounts log in with their name.
//! - [`RuntimeClock`] is the runtime's wall clock, and [`RuntimeConfig`] its
//!   settings.
//! - [`ChatQueue`] is a bot's outbound chat: a bounded queue with a rate
//!   limit, shared by user chat and mode chat.
//! - [`ModeRunner`] runs a bot's mode in one session: a step mode's plan
//!   itself, and a scripted mode through its script runner (the `script`
//!   module's docs; ADR-0043). A script's instance, the bot's
//!   limiter and its chat watch live in the bot's [`ScriptSlot`], which
//!   the supervisor keeps; a [`ScriptEvent`] tells the app a script's
//!   status, its error and its log.
//! - [`BotActor`] is one bot's actor. It takes a [`BotCommand`] per `Fleet`
//!   call through its [`BotInbox`] and ends with an [`ActorExit`].
//! - [`Fleet`] is the runtime's API, and [`Supervisor`] the task behind it:
//!   it runs one actor per bot, restarts an actor that crashes without
//!   skipping its backoff, and shuts the fleet down within a timeout.
//! - [`FleetEvent`]s tell the app what happened to a bot.
//! - A [`FactsWatch`] tells whoever asked for it a bot's live facts while
//!   it's held; its bot's [`FactsSlot`], which the supervisor keeps, holds
//!   what waits for it (the `facts` module's docs; ADR-0063).
//! - A [`ViewWatch`] tells what's around a bot, message by message, and its
//!   [`ViewSlot`] is the same to it (the `view` module's docs; ADR-0076).
//! - [`HangNotes`] is what of the bots' hangs outlives the fleet, for an agent
//!   that starts again; a [`HangKeeper`] writes it down (P18.49).
//! - [`SnapshotOwner`] holds a bot's snapshot `watch`, and its actors
//!   publish through a [`SnapshotPublisher`]. Together they keep the
//!   `afkfleet_bots{state}` gauge, one of the runtime's four metrics (P4.9):
//!   the bots per state, reconnects, watchdog trips and actor restarts.

mod actor;
mod chat;
mod clock;
mod config;
mod credentials;
mod event;
mod facts;
mod failure_log;
mod fleet;
mod hangs;
mod look;
mod metrics;
mod mode;
mod script;
mod snapshot;
mod view;

pub use actor::{
    ActorExit, BotActor, BotActorParts, BotCommand, BotInbox, CrashedTask, InboxError,
};
pub use chat::{
    ChatBucket, ChatDelivery, ChatError, ChatFailure, ChatQueue, ChatTicket, ChatTickets, ModeChat,
};
pub use clock::RuntimeClock;
pub use config::RuntimeConfig;
pub use credentials::OfflineCredentials;
pub use event::{FleetEvent, FleetEventKind};
pub use facts::{FACTS_PACE, FACTS_PATIENCE, FactsSlot, FactsWatch};
pub use fleet::{
    CapacitySetting, Fleet, FleetError, FleetParts, FleetSetupError, SendChatError, ShutdownReport,
    Supervisor,
};
pub use hangs::{HangKeeper, HangNotes, Unkept};
pub use look::{LOOK_TIMEOUT, Look, LookError};
pub use mode::ModeRunner;
pub use script::{
    Life, LoggedValue, NotSent, ScriptEvent, ScriptFeed, ScriptInbox, ScriptLog, ScriptParts,
    ScriptPrograms, ScriptSlot, ScriptStatus, ScriptTurns, script_feed,
};
pub use snapshot::{SnapshotOwner, SnapshotPublisher};
pub use view::{VIEW_PACE, ViewNews, ViewSlot, ViewWatch};
