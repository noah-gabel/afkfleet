//! A Bedrock bot's way to its server: what of it reads and decides (Plan.md
//! P18.55; ADR-0067, C1). **No bot uses it yet:** what dials comes with this
//! task's second part, and a Bedrock bot's session with P18's part G1.
//!
//! The translator speaks Bedrock for the bot and can't leave its own
//! network. So the agent dials for it, through one gate for one bot's one
//! connection: the translator asks the gate, the gate asks the server, and
//! the game then runs through ports of the gate's. A server's answer names
//! the addresses the game runs over, so whoever dials for a stranger's server
//! has to judge each one.
//!
//! - [`request`]: what the translator may ask, and the gate's replies. Two
//!   requests exist, and the gate writes each anew.
//! - [`offer`]: the translator's offer, its own address taken out.
//! - [`answer`]: the server's answer, read into a type and written anew, so
//!   the translator gets nothing the gate didn't understand.
//! - [`address`]: which addresses may be dialled, by the agent's
//!   [`TargetPolicy`](fleet_core::net::TargetPolicy) and three rules of the
//!   gate's own.
//! - [`limits`]: what all of that may cost.
//! - [`error`]: why a gate doesn't open or refuses an answer.
//!
//! Nothing here opens a socket. **An offer carries the bot's login and an
//! answer a stranger's text:** neither is in any `Debug` or error of this
//! module, and nothing here writes a log line.

pub mod address;
pub mod answer;
pub mod error;
pub mod limits;
pub mod offer;
pub mod request;
#[cfg(test)]
mod samples;
mod sdp;
