//! fleet-mc against real Minecraft servers in local containers (Plan.md P3.6
//! to P3.8; ADR-0008, ADR-0011).
//!
//! Each `slow_` scenario starts its own `itzg/minecraft-server` container and
//! runs several steps against it. nextest can't share a container between
//! test processes, so the slow profile runs them one at a time, and they need
//! Docker: run them with `just test-slow`, which also turns on fleet-mc's
//! test-only `fault-injection` feature for the actions and containment
//! scenarios, which add systems to a session's App. The `pins` and `threads`
//! tests, and the account-file tests of `real_account`, are fast and run
//! with every `just test`.
//!
//! The `manual_` scenario needs the user's real credentials, so only the user
//! runs it, with `just test-real-account`; no other nextest profile includes
//! it.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions would count as library code.
#![cfg(test)]

#[cfg(feature = "fault-injection")]
mod actions;
#[cfg(feature = "fault-injection")]
mod chat_lines;
#[cfg(feature = "fault-injection")]
mod checks;
#[cfg(feature = "fault-injection")]
mod containment;
#[cfg(feature = "fault-injection")]
mod hand;
mod harness;
#[cfg(feature = "fault-injection")]
mod hud;
#[cfg(feature = "fault-injection")]
mod live;
#[cfg(feature = "fault-injection")]
mod menus;
mod offline;
mod online;
#[cfg(feature = "fault-injection")]
mod operator;
mod pins;
mod real_account;
#[cfg(feature = "fault-injection")]
mod relay;
#[cfg(feature = "fault-injection")]
mod riding;
#[cfg(feature = "fault-injection")]
mod screens;
#[cfg(feature = "fault-injection")]
mod scripted;
#[cfg(feature = "fault-injection")]
mod slot_and_line;
mod teardown;
mod threads;
#[cfg(feature = "fault-injection")]
mod view;
#[cfg(feature = "fault-injection")]
mod witness;
