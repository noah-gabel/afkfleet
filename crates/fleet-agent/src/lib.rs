//! The afkfleet agent: it runs the bots.
//!
//! The agent is the imperative shell around [`fleet_runtime`] and [`fleet_mc`].
//! It reads its config, sets up logging, wires the Minecraft adapter to the
//! runtime and reports the bots' state. In standalone mode (development
//! only) the config lists the bots; in managed mode (Phase 10) the server
//! assigns them.
//!
//! # Modules
//! - [`cli`]: the command line of the `afkfleet-agent` binary.
//! - [`config`]: `agent.toml` plus `AFKFLEET_AGENT__…` environment variables,
//!   validated into the settings the runtime and the adapter take.
//! - [`telemetry`]: logging, with azalea's caps and a panic hook that logs
//!   through `tracing`.
//! - [`diagnostics`]: fleet-mc's numbers, sampled into metrics.
//! - [`metrics_endpoint`]: `GET /metrics` on `[metrics] bind`, answered by a
//!   responder of the agent's own (P12.4).
//! - [`enroll`]: the `enroll` command: the agent's key, its certificate from
//!   the server's enrollment, and both stored owner-only.
//! - [`gate`]: what a Bedrock bot's way to its server reads and decides
//!   (P18.55); no bot uses it yet.
//! - [`signals`]: the signals that stop the agent.
//! - [`heartbeat`]: the file the agent touches while its fleet answers.
//! - [`healthcheck`]: the `healthcheck` command's check of that file.
//! - [`managed`]: managed mode: the session credentials the server grants
//!   (P10.6); the control stream's client comes with P10.7.
//! - [`stopwatch`]: the OS's monotonic clock, which the fleet times a
//!   script's hooks by.
//! - [`run`]: the fleet's run, from the first bot to the exit code.
//!
//! The binary (`src/main.rs`) only wires these together: it loads the
//! config before the async runtime starts, installs the TLS provider and the
//! metrics recorder, and passes fleet-mc's `AzaleaConnector`, the OS's
//! signals and the heartbeat file to [`run::run`]. Its `healthcheck` command
//! loads the same config and runs [`healthcheck::check`].

pub mod cli;
pub mod config;
pub mod diagnostics;
pub mod enroll;
pub mod gate;
pub mod healthcheck;
pub mod heartbeat;
mod http_head;
pub mod managed;
pub mod metrics_endpoint;
pub mod run;
pub mod signals;
pub mod stopwatch;
pub mod telemetry;
