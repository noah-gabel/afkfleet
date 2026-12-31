//! The agent's config: `agent.toml` plus `AFKFLEET_AGENT__…` environment
//! variables (Plan.md Appendix A, ADR-0014).
//!
//! [`load`] reads the file at the exact path it's given, lets environment
//! variables override any key (`AFKFLEET_AGENT__RUNTIME__MAX_BOTS=20`), and
//! validates everything into an [`AgentConfig`]: the settings the runtime and
//! the Minecraft adapter take, and the bots of a standalone agent.
//!
//! - **Unknown keys are errors,** in the file and in the environment, so a
//!   typo can't silently keep a default.
//! - **Parse errors stop at the first** (bad TOML, a wrong type, an unknown
//!   key): nothing can be checked after them.
//! - **Validation reports every problem at once,** each with its key path
//!   (`standalone.bots[1].username`), and never echoes a value.
//! - **Standalone accounts are offline accounts** by construction: a bot
//!   entry only has a `username`.
//!
//! Secrets never go in this file; Phase 10's keys only name files,
//! `[control_plane] private_targets` lists the private networks a managed
//! agent's bots may dial, and `public_targets` says whether they may dial
//! public addresses. `[translator]` names the translator that speaks Bedrock
//! for a managed agent's bots; it's read and checked, and nothing uses it yet
//! (Plan.md P18.55, ADR-0067).
//!
//! The loader, the generic error types and the `[log]` types come from
//! fleet-startup (ADR-0015); this module re-exports them under their old
//! paths.

mod error;
mod raw;
mod validate;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use fleet_core::bot::BotAccount;
use fleet_core::disconnect::ConflictTexts;
use fleet_core::mode::{ModeDefinition, ModePreset};
use fleet_core::net::{PrivateTargets, TargetPolicy};
use fleet_core::resilience::{CircuitPolicy, RetryPolicy};
use fleet_core::script::Script;
use fleet_core::value::{AgentName, Host, McUsername, ServerAddress};
use fleet_mc::McConfig;
use fleet_runtime::RuntimeConfig;
use raw::RawConfig;

pub use error::{ConfigError, Problem, ProblemKind, Problems, ScriptFileError};
pub use fleet_startup::config::{
    KeyPath, KeySegment, LogConfig, LogFilter, LogFilterError, LogFormat, ParseError, ParseProblem,
    ParseSource, UnknownLogFormatError,
};

/// The prefix of the environment variables that override config keys:
/// `AFKFLEET_AGENT__` plus the key path in capitals, with `__` between the
/// parts (`AFKFLEET_AGENT__RUNTIME__MAX_BOTS`).
pub const ENV_PREFIX: &str = "AFKFLEET_AGENT__";

/// The file name of the default heartbeat file, in the OS's temp directory.
pub const DEFAULT_HEARTBEAT_FILE_NAME: &str = "afkfleet-agent.alive";

/// The agent's validated config.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentConfig {
    /// The agent's name, for its logs and later the app.
    pub name: AgentName,
    /// The runtime's settings; `[runtime]` sets the connect, watchdog,
    /// liveness and shutdown timeouts and `max_bots`.
    pub runtime: RuntimeConfig,
    /// The Minecraft adapter's settings; `[runtime] max_abandoned_threads`
    /// sets the abandoned-thread limit.
    pub mc: McConfig,
    /// The reconnect backoff (`[retry]`).
    pub retry: RetryPolicy,
    /// The circuit breaker (`[retry] circuit_*`).
    pub circuit: CircuitPolicy,
    /// The file the agent touches while it's healthy (P5.5); an absolute path.
    pub heartbeat_file: PathBuf,
    /// How the agent logs (`[log]`).
    pub log: LogConfig,
    /// Standalone or managed.
    pub mode: AgentMode,
    /// Where the metrics endpoint listens (`[metrics] bind`; Plan.md P12.4,
    /// ADR-0022, S10): an IP address and a port other than 0. `None` when
    /// the section is absent: then the agent has no metrics listener. An
    /// internal port only: never published beyond the host.
    pub metrics: Option<SocketAddr>,
    /// The translator for Bedrock bots (`[translator]`). `None` when the
    /// section is absent: then the agent runs Java bots alone, and a
    /// standalone agent never has one.
    pub translator: Option<TranslatorConfig>,
}

/// `[translator]`: the program that speaks Bedrock for this agent's Bedrock
/// bots (ADR-0067). It runs beside the agent, on a network the two share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslatorConfig {
    /// The name or the IP address of `address`.
    pub host: Host,
    /// The port of `address`, on which it takes the bots' Java connections.
    /// Never 0.
    pub port: u16,
    /// Whether a bot joins only servers that answer over HTTPS. Off, a server
    /// without TLS is asked over plain HTTP, as the game itself does.
    pub require_https: bool,
}

/// Where the agent's bots come from.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentMode {
    /// `[standalone]`: the config lists the bots (development only, offline
    /// accounts). At least one, at most `[runtime] max_bots`.
    Standalone(Vec<StandaloneBot>),
    /// `[control_plane]`: the server assigns the bots (Phase 10).
    ControlPlane(ControlPlaneConfig),
}

impl AgentMode {
    /// Which addresses its bots may dial: every one in standalone mode,
    /// whose servers the operator names; in managed mode, whose servers
    /// users set, the listed private ones, and public ones unless
    /// `public_targets` is false (ADR-0019, S46, S69; ADR-0020, U50).
    #[must_use]
    pub fn target_policy(&self) -> TargetPolicy {
        match self {
            Self::Standalone(_) => TargetPolicy::Unchecked,
            Self::ControlPlane(plane) => TargetPolicy::Checked {
                private: plane.private_targets.clone(),
                public: plane.public_targets,
            },
        }
    }
}

/// One `[[standalone.bots]]` entry. It has no ID yet: the agent mints one
/// at every start (P5.3).
#[derive(Debug, Clone, PartialEq)]
pub struct StandaloneBot {
    /// The offline account's name.
    pub username: McUsername,
    /// The server to join.
    pub server: ServerAddress,
    /// What it runs: a preset mode, or a script.
    pub mode: StandaloneMode,
    /// Kick texts that count as a duplicate login (empty by default).
    pub conflict_texts: ConflictTexts,
}

impl StandaloneBot {
    /// The bot's account: always an offline one.
    #[must_use]
    pub fn account(&self) -> BotAccount {
        BotAccount::Offline(self.username.clone())
    }
}

/// What a standalone bot runs: `mode = "<preset>"`, or `script = { file =
/// "…", … }`, a scripted mode read from a file at load, for development
/// and the live tests (Plan.md P15.22).
#[derive(Debug, Clone, PartialEq)]
pub enum StandaloneMode {
    /// A preset mode.
    Preset(ModePreset),
    /// A scripted mode at the newest script API level.
    Script {
        /// The file its text was read from.
        file: PathBuf,
        /// The script, its settings and its declarations, which fleet-core
        /// checked; the runtime compiles it at the bot's start.
        script: Script,
    },
}

impl StandaloneMode {
    /// The mode the bot runs.
    #[must_use]
    pub fn definition(&self) -> ModeDefinition {
        match self {
            Self::Preset(preset) => preset.definition(),
            Self::Script { script, .. } => ModeDefinition::scripted(script.clone()),
        }
    }

    /// Its name for the log: the preset's, or `script`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Preset(preset) => preset.name(),
            Self::Script { .. } => "script",
        }
    }
}

impl From<ModePreset> for StandaloneMode {
    fn from(preset: ModePreset) -> Self {
        Self::Preset(preset)
    }
}

/// `[control_plane]`: how a managed agent reaches the server. Phase 5 only
/// checks that the keys are there; Phase 10 checks the URL and the files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlPlaneConfig {
    /// The server's gRPC URL.
    pub url: String,
    /// The CA certificate that signs the server's certificate.
    pub ca_cert_file: PathBuf,
    /// The agent's client certificate.
    pub cert_file: PathBuf,
    /// The agent's private key.
    pub key_file: PathBuf,
    /// The private networks its bots may dial, empty by default; a
    /// never-class address is never dialled (ADR-0019, S46, S69).
    pub private_targets: PrivateTargets,
    /// `[control_plane] public_targets`: whether its bots may dial public
    /// addresses, `true` when left out (ADR-0020, U50). The definition of done's
    /// agent sets it to `false`.
    pub public_targets: bool,
}

/// Loads the config from the file at `path`, then from `AFKFLEET_AGENT__…`
/// environment variables, and validates it.
///
/// The file must exist at exactly this path; parent directories aren't
/// searched.
///
/// # Errors
/// - [`ConfigError::NotFound`](fleet_startup::config::ConfigError::NotFound)
///   when there's no file at `path`.
/// - [`ConfigError::Parse`](fleet_startup::config::ConfigError::Parse) for
///   the first thing that can't be read: bad TOML, a value of the wrong
///   type, or an unknown key.
/// - [`ConfigError::Invalid`](fleet_startup::config::ConfigError::Invalid)
///   with every problem validation finds.
pub fn load(path: &Path) -> Result<AgentConfig, ConfigError> {
    let raw = fleet_startup::config::extract::<RawConfig, ProblemKind>(path, ENV_PREFIX)?;
    validate::validate(&raw)
}
