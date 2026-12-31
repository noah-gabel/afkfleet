//! A Bedrock bot's way to its server (P18.55; ADR-0073, ADR-0067, C1). **No
//! bot uses it yet:** a Bedrock bot's session comes with P18's part G1.
//!
//! The translator speaks Bedrock for the bot and can't leave its own
//! network. So the agent dials for it, through one gate for one bot's one
//! connection: the translator asks the gate, the gate asks the server, and
//! the game then runs through ports of the gate's. A server's answer names
//! the addresses the game runs over, so whoever dials for a stranger's server
//! has to judge each one.
//!
//! What reads and decides, and opens no socket:
//! - [`request`]: what the translator may ask, and the gate's replies. Two
//!   requests exist, and the gate writes each anew.
//! - [`offer`]: the translator's offer, its own address taken out.
//! - [`answer`]: the server's answer, read into a type and written anew, so
//!   the translator gets nothing the gate didn't understand.
//! - [`address`]: which addresses may be dialled, by the agent's
//!   [`TargetPolicy`] and three rules of the gate's own.
//! - [`limits`]: what all of that may cost.
//! - [`error`]: why a gate doesn't open, and why it ends.
//!
//! What dials:
//! - `client`: the agent's one HTTP client, which asks the server.
//! - `relay`: the game's datagrams, to judged addresses alone.
//! - `route`: the agent's own address on the way to another.
//! - `serving`: one gate's run, from the translator's first connection to the
//!   end.
//! - `metrics`: what of it is counted.
//!
//! **An offer carries the bot's login and an answer a stranger's text:**
//! neither is in any `Debug`, error or log line of this module.
//!
//! **For a Bedrock bot's session:** build [`Gates`] once, when the agent
//! starts and only with `[translator]` set. For each attempt, once the login
//! is there, [`Gates::open`] a gate and tell the translator its
//! [`Gate::address`]. When the bot's connection fails, [`Gate::ended`] says
//! why; when its session is over, drop the [`Gate`].

pub mod address;
pub mod answer;
mod client;
pub mod error;
pub mod limits;
mod metrics;
pub mod offer;
#[cfg(test)]
mod over_loopback;
mod relay;
pub mod request;
mod route;
#[cfg(test)]
mod samples;
mod sdp;
#[cfg(test)]
mod servers;
mod serving;

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use fleet_core::net::TargetPolicy;
use fleet_core::value::ServerAddress;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use tracing::{Instrument as _, info};

use self::address::{AddressRules, Lookup, Ours, SystemLookup, UncheckedTargets};
use self::client::{Client, Dial};
use self::error::{GateEnd, OpenError};
use self::limits::Limits;
use self::metrics::Counted;
use self::serving::{Serving, tell_blocked};

pub use self::client::{BuildError, Roots};

/// How an agent's gates work, beside its policy on addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateSettings {
    /// `[translator] require_https`: no server without TLS.
    pub require_https: bool,
    /// Whose certificates a server's is checked against.
    pub roots: Roots,
    /// What a gate may cost.
    pub limits: Limits,
}

impl GateSettings {
    /// An agent's: the system's roots and the default limits.
    #[must_use]
    pub fn new(require_https: bool) -> Self {
        Self {
            require_https,
            roots: Roots::System,
            limits: Limits::default(),
        }
    }
}

/// Why an agent can't have gates.
#[derive(Debug, thiserror::Error)]
pub enum GatesError {
    /// Its policy checks no address.
    #[error(transparent)]
    Unchecked(#[from] UncheckedTargets),
    /// Its HTTP client can't be built.
    #[error(transparent)]
    Client(#[from] BuildError),
}

/// What all gates of an agent share.
pub struct Gates<L = SystemLookup> {
    client: Arc<Client<L>>,
    /// The agent's policy. Each gate has it beside its own two addresses.
    rules: AddressRules,
    limits: Limits,
}

/// One bot's way to its server, for one connection. **Dropping it ends it,**
/// with its tasks and its ports.
#[derive(Debug)]
pub struct Gate {
    address: SocketAddr,
    end: watch::Receiver<Option<GateEnd>>,
    /// The gate's one task, which owns every other. Dropping the set aborts it.
    _task: JoinSet<()>,
}

impl<L: Lookup + 'static> Gates<L> {
    /// The gates of an agent whose bots may dial `targets`, which looks names
    /// up with `lookup`. It reads the system's roots from disk and registers
    /// the gates' metrics, so it's called once, when the agent starts.
    ///
    /// # Errors
    /// [`GatesError`] for a policy that checks nothing, as a standalone
    /// agent's does, and when TLS can't be set up.
    pub fn try_new(
        settings: &GateSettings,
        targets: TargetPolicy,
        lookup: L,
    ) -> Result<Self, GatesError> {
        // No address is anyone's own before the first gate: loopback never
        // counts as one.
        let nobodys = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let rules = AddressRules::try_new(
            targets,
            Ours {
                agent: nobodys,
                translator: nobodys,
            },
        )?;
        let dial = Dial::new(lookup, settings.limits);
        let client = Client::try_new(dial, settings.require_https, &settings.roots)?;
        metrics::register();
        Ok(Self {
            client: Arc::new(client),
            rules,
            limits: settings.limits,
        })
    }

    /// Opens a gate to `server` for one bot's one connection, for the
    /// translator at `translator`: the address that the login and the bot's
    /// connection go to as well. It lives in the caller's span until it's over,
    /// dropped, or `stop` is cancelled.
    ///
    /// It asks the server nothing yet. The translator has [`Limits::wait`] from
    /// here to come, so the login is fetched before.
    ///
    /// # Errors
    /// [`OpenError`] for a server that may not be dialled or has no address,
    /// and when the agent has no way to the translator.
    pub async fn open(
        &self,
        server: &ServerAddress,
        translator: IpAddr,
        stop: &CancellationToken,
    ) -> Result<Gate, OpenError> {
        let translator = translator.to_canonical();
        let agent = route::own_address_towards(translator)
            .map_err(|error| OpenError::NoTranslator(error.kind()))?;
        let rules = self.rules.beside(Ours { agent, translator });
        // Judged here so that a server that's refused never costs a login's
        // connection. What's dialled is looked up and judged anew.
        self.client
            .dial()
            .addresses(&rules, server.host())
            .await
            .inspect_err(|error| tell_blocked(server, error))?;

        let not_listening = |error: io::Error| OpenError::NotListening(error.kind());
        // An address, so no lookup: the bind waits for nothing.
        let listener = TcpListener::bind((agent, 0)).await.map_err(not_listening)?;
        let address = listener.local_addr().map_err(not_listening)?;
        let (end, ended) = watch::channel(None);
        let serving = Serving {
            client: Arc::clone(&self.client),
            rules,
            server: server.clone(),
            translator,
            agent,
            limits: self.limits,
            end,
            _counted: Counted::new(ended.clone()),
        };
        let mut task = JoinSet::new();
        task.spawn(serving.run(listener, stop.child_token()).in_current_span());
        info!("a gate to a Bedrock server is open");
        Ok(Gate {
            address,
            end: ended,
            _task: task,
        })
    }
}

impl<L> core::fmt::Debug for Gates<L> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Gates").finish_non_exhaustive()
    }
}

impl Gate {
    /// Where the translator finds it: the agent's address on the network the
    /// two share, and a port of this gate's own.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// Waits until the gate is over, and says why. Where the translator is
    /// sent a status, the reason is there before it. Where its connection is
    /// just closed (it was too slow, connected too often or was gone, or the
    /// agent stops), the reason follows at once. So after the bot's connection
    /// failed there's nothing to wait for. It may be asked again.
    ///
    /// It waits as long as the game lasts, so it's raced against the bot's
    /// session. Cancel-safe.
    pub async fn ended(&mut self) -> GateEnd {
        match self.end.wait_for(Option::is_some).await {
            Ok(end) => end.unwrap_or(GateEnd::Stopped),
            // Its task is gone without a word, which only a panic does.
            Err(_gone) => GateEnd::Broken(io::ErrorKind::Other),
        }
    }
}
