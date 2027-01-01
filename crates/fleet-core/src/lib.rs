//! The pure domain core of afkfleet.
//!
//! This crate holds the business rules: domain types and value objects, the bot
//! state machine, retry and circuit-breaker policies, mode scheduling,
//! `authorize()` and the Minecraft port traits. It does no IO and depends on
//! neither tokio nor azalea, so every rule here can be tested deterministically.
//!
//! # Modules
//! - [`id`]: typed IDs for users, accounts, bots, agents and modes.
//! - [`value`]: server addresses, the names of Minecraft accounts, users
//!   and agents, and Minecraft profiles' UUIDs.
//! - [`account`]: what a linked Minecraft account is (Microsoft or offline)
//!   and where it stands.
//! - [`chat`]: the messages bots send, and sanitized messages they receive.
//! - [`disconnect`]: why a session ended, and whether the bot retries.
//! - [`enrollment`]: an agent's enrollment: the token's rules and the
//!   bundle the server's host hands the agent.
//! - [`agent`]: an agent's admission to the control plane: which of its
//!   certificates admit it, and which refusals are audited.
//! - [`resilience`]: retry backoff, failure windows and the circuit breaker.
//! - [`bot`]: the bot state machine, a bot's spec and status, and what its
//!   state reads as.
//! - [`placement`]: which agent runs which bot: the scheduler's choice and
//!   the reconciler's diff.
//! - [`mode`]: what a bot does while it's online, and the presets.
//! - [`script`]: what a scripted mode is made of and bound by: its declared
//!   messages and chat patterns, its inputs, facts, limits and guards.
//! - [`net`]: IP networks, and which addresses a managed agent's bots may
//!   dial.
//! - [`live`]: a bot's live facts for a page that is open: its health and
//!   food, its place and its inventory, as values that any hop may merge.
//! - [`live_view`]: the blocks and entities around a bot, as messages for the
//!   app that draws them.
//! - [`hud`]: a server's sidebar, as a player reads it, and one value of it
//!   found by its label.
//! - [`mc`]: the Minecraft ports the runtime drives a session through.
//! - [`authz`]: who may do what, decided by [`authz::authorize`].
//! - [`pki`]: the control plane's keys and certificate fingerprints, shared by the
//!   server and the agent.
//! - [`audit`]: the vocabulary of the server's audit log.
//! - [`auth`]: the rules of authentication, such as what a new password
//!   must be.
//! - [`retention`]: what the server's retention keeps, and where each run
//!   cuts.
//! - [`time`]: saturating arithmetic on points in time and durations.
//! - [`system`]: the clock and secure-randomness ports the server reads time
//!   and random bytes through, and minting IDs from them.
//! - [`text`]: sanitizing untrusted text for a log line.
//!
//! # How it fits together
//! A bot's actor (in fleet-runtime) feeds every command and session event to
//! [`bot::transition`], which returns the next state and the [`bot::Effect`]s
//! to execute. The actor runs them through the [`mc`] ports:
//! [`mc::MinecraftConnector`] starts a session, and [`mc::SessionHandle`]
//! acts in it. [`disconnect::DisconnectReason::classify`] decides what an
//! ended session means, with a bot's [`disconnect::ConflictTexts`] on top,
//! and the [`resilience`] policies decide how long to
//! wait before the next attempt. While the bot is online, a
//! [`mode::ModePlan`] decides what it does and when, as
//! [`mode::GameAction`]s for the session and chat for the chat queue. On the
//! server, [`authz::authorize`] decides every request.
//!
//! # Conventions
//! These hold for the whole crate (ADR-0010):
//! - **Time is passed in.** Functions take `now: DateTime<Utc>`, and core never
//!   reads a clock. Only the session's liveness stamps are monotonic
//!   `Instant`s, written by the adapter.
//! - **Randomness is passed in** as `&mut impl Rng`, and core types never
//!   store a random number generator. IDs take 10 random bytes from the
//!   caller instead.
//! - **The server's ports.** The server reads the time and secure random
//!   bytes through [`system::Clock`] and [`system::SecureRandom`], whose
//!   implementations live outside core (ADR-0015). Core only names them.
//! - **Errors.** Each module that can fail has its own error enum. Its
//!   variants carry context, such as an index, a length or a limit, and never
//!   the untrusted input, so an error message can't carry it into a log.
//!   [`bot::transition`], [`disconnect::DisconnectReason::classify`],
//!   [`disconnect::ConflictTexts::classify`] and the chat sanitizer are total
//!   and return no errors.
//! - **Stored formats.** Value objects and modes deserialize through their
//!   validating constructors. Changes to stored JSON are additive only, and a
//!   new action or schedule type fails to load on an older server instead of
//!   running in part. Runtime types such as [`bot::BotState`], [`bot::BotSpec`],
//!   [`disconnect::DisconnectReason`], [`mc::SessionCredentials`] and
//!   [`mc::BedrockLogin`] have no serde: their wire formats come with the proto
//!   and DTO conversions.
//! - **Secrets** are `SecretString`s or `SecretBox`es, whose `Debug` output is
//!   redacted.

pub mod account;
pub mod agent;
pub mod audit;
pub mod auth;
pub mod authz;
pub mod backup;
pub mod bot;
pub mod chat;
pub mod disconnect;
pub mod enrollment;
pub mod hud;
pub mod id;
pub mod live;
pub mod live_view;
pub mod mc;
pub mod mode;
pub mod net;
pub mod pki;
pub mod placement;
pub mod resilience;
pub mod retention;
pub mod script;
pub mod server_settings;
pub mod system;
pub mod text;
pub mod time;
pub mod value;
