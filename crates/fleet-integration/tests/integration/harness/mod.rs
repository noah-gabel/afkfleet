//! What every case is built from (ADR-0019, S72).
//!
//! - [`server`]: the real server: `app_with` over a manual clock and seeded
//!   randomness, then serve's own `open`, `grpc_port` and `serve`, its PKI
//!   written by `pki init` and its database in the test's folder; stopped by
//!   a signal and started again on the same database, PKI and addresses.
//! - [`agent`]: a managed agent, enrolled with the server for real, run
//!   in-process through `fleet_agent::run::run`, its bots on the ledger's
//!   fake connector; stopped by a signal, or crashed.
//! - [`proxy`]: the stalling proxy between each agent and the gRPC port.
//! - [`ledger`]: the bots' sessions across every agent run, which fails a
//!   case that ever runs one account twice.
//! - [`client`]: the Owner, logged in with 2FA, who changes bots only
//!   through the real HTTP API.
//! - [`live`]: the Owner's live events socket, read by a task of its own,
//!   each update logged (P11.7, S58).
//! - [`logs`]: the one log of the server and every agent, which wakes the
//!   waits.
//! - [`hooks`]: how long a case's scripts ran and why one stopped, read
//!   from that log (ADR-0057).
//! - [`paper`]: the Paper harness for the live trading cases, and the
//!   records its plugin writes (Plan.md P16.17, P16.18).
//! - [`trades`]: the long run's ledger: double buys, silent misses and
//!   clicks onto another screen, counted from the harness's records.
//! - [`world`]: all of them for one case.

pub(crate) mod agent;
pub(crate) mod client;
pub(crate) mod hooks;
pub(crate) mod ledger;
pub(crate) mod live;
pub(crate) mod logs;
pub(crate) mod microsoft;
pub(crate) mod paper;
pub(crate) mod proxy;
pub(crate) mod server;
pub(crate) mod trades;
pub(crate) mod world;
