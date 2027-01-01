//! The slow tests' local Minecraft servers, and helpers to drive sessions
//! against them.
//!
//! Every vanilla server is an `itzg/minecraft-server` container with the
//! image and `VERSION` pinned in `deploy/compose.dev.yaml` (the `pins` test
//! checks that). The Paper harness (Plan.md P16.1, ADR-0049) is the image
//! `just paper-image` builds from `deploy/docker/paper.Dockerfile`, Paper 26.4.1
//! with afkfleet's test plugin. Only a server's game port is published, on
//! `127.0.0.1` and a random port; RCON stays inside the container and is
//! reached with `rcon-cli`, or the harness's own `rcon`.

use core::future::Future;
use core::time::Duration;

use fleet_core::chat::{ChatKind, ChatSender, IncomingChat};
use fleet_core::id::BotId;
use fleet_core::mc::{
    ConnectParams, MinecraftConnector, SessionCredentials, SessionEvent, SessionEvents,
};
use fleet_core::value::ServerAddress;
use fleet_mc::{AzaleaConnector, McEvents, McSession};
use testcontainers::core::{ExecCommand, IntoContainerPort, WaitFor};
use testcontainers::runners::AsyncRunner;
use testcontainers::{ContainerAsync, GenericImage, ImageExt};

/// The test server's image, as `deploy/compose.dev.yaml` pins it.
pub(crate) const IMAGE: &str = "itzg/minecraft-server";
/// The image's tag and digest, as `deploy/compose.dev.yaml` pins them.
pub(crate) const TAG: &str =
    "2026.9.2-java25@sha256:de5d1b1a83eba576f6c8a688fac2a3523ce457724cdebc8ea48d7818b74cdf6e";
/// The Minecraft version of the pinned azalea (ADR-0003).
pub(crate) const VERSION: &str = "26.4.1";

/// The Paper harness's image, as `just paper-image` builds it; never pulled.
/// Only the scenarios behind `fault-injection` start it.
#[cfg(feature = "fault-injection")]
pub(crate) const PAPER_IMAGE: &str = "afkfleet-paper";
/// Its tag.
#[cfg(feature = "fault-injection")]
pub(crate) const PAPER_TAG: &str = "test";

/// The game port inside the container.
const GAME_PORT: u16 = 25_565;
/// The first start downloads the server jar and generates the world.
const STARTUP: Duration = Duration::from_secs(300);
/// The upper bound for waits that only run out when a test fails.
pub(crate) const WITHIN: Duration = Duration::from_secs(60);
/// The connect timeout the sessions get (the agent's default, ADR-0011).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// How the server checks the accounts that join.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Any name may join, unverified: what the dev stack runs.
    Offline,
    /// Every join is checked with Mojang's session server, and chat must be
    /// signed. Reaching Mojang needs internet.
    Online,
}

/// The Paper harness's anti-xray, in a generated world (`harness/paper/server/start.sh`).
#[cfg(feature = "fault-injection")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AntiXray {
    Off,
    /// Engine mode 1: an ore in the rock looks like rock.
    Hides,
    /// Engine mode 2: rock looks like ores and holes.
    Fakes,
}

/// A running test server. Dropping it removes the container.
pub(crate) struct Server {
    container: ContainerAsync<GenericImage>,
    port: u16,
    /// The program in the container that runs an RCON command.
    rcon: &'static str,
}

impl Server {
    /// Starts a server and waits until it's healthy. It protects no
    /// block around its spawn.
    pub(crate) async fn start(mode: Mode) -> Self {
        Self::start_with(mode, 0).await
    }

    /// [`start`](Self::start), with `spawn_protection` blocks around the
    /// world's spawn that only an operator may change. A vanilla server
    /// applies it only once it has an operator at all.
    pub(crate) async fn start_with(mode: Mode, spawn_protection: u8) -> Self {
        let online = match mode {
            Mode::Offline => "FALSE",
            Mode::Online => "TRUE",
        };
        let container = GenericImage::new(IMAGE, TAG)
            .with_wait_for(WaitFor::healthcheck())
            .with_env_var("EULA", "TRUE")
            .with_env_var("TYPE", "VANILLA")
            .with_env_var("VERSION", VERSION)
            .with_env_var("ONLINE_MODE", online)
            .with_env_var("ENFORCE_SECURE_PROFILE", online)
            .with_env_var("LEVEL_TYPE", "minecraft:flat")
            .with_env_var("VIEW_DISTANCE", "4")
            .with_env_var("SIMULATION_DISTANCE", "4")
            .with_env_var("SPAWN_PROTECTION", spawn_protection.to_string())
            .with_env_var("MODE", "survival")
            .with_env_var("DIFFICULTY", "peaceful")
            .with_env_var("ENABLE_AUTOPAUSE", "FALSE")
            .with_env_var("ENABLE_RCON", "TRUE")
            .with_env_var("MEMORY", "1G")
            // Port 0: Docker picks a free host port.
            .with_mapped_port(0, GAME_PORT.tcp())
            .with_host_config_modifier(|config| {
                // Only the game port, and only on loopback: an offline-mode
                // server lets anyone join under any name.
                config.publish_all_ports = Some(false);
                for binding in config
                    .port_bindings
                    .iter_mut()
                    .flat_map(|bindings| bindings.values_mut())
                    .flatten()
                    .flatten()
                {
                    binding.host_ip = Some("127.0.0.1".to_owned());
                }
            })
            .with_startup_timeout(STARTUP)
            .start()
            .await
            .expect("the Minecraft container didn't start (is Docker running?)");
        let port = container
            .get_host_port_ipv4(GAME_PORT.tcp())
            .await
            .expect("the container's game port isn't published");
        Self {
            container,
            port,
            rcon: "rcon-cli",
        }
    }

    /// Starts the Paper harness (ADR-0049) and waits until it's done
    /// loading. Its image must have been built: `just test-slow` builds it
    /// first (`just paper-image`), and nothing pulls one of that name.
    #[cfg(feature = "fault-injection")]
    pub(crate) async fn start_paper() -> Self {
        Self::start_paper_with(None).await
    }

    /// [`start_paper`](Self::start_paper), in a generated world with this anti-xray.
    #[cfg(feature = "fault-injection")]
    pub(crate) async fn start_paper_with(anti_xray: Option<AntiXray>) -> Self {
        let built = std::process::Command::new("docker")
            .args(["image", "inspect", "--format", "{{.Id}}"])
            .arg(format!("{PAPER_IMAGE}:{PAPER_TAG}"))
            .output()
            .expect("docker didn't run (is Docker running?)");
        assert!(
            built.status.success(),
            "the Paper harness's image isn't built: run `just paper-image` (`just test-slow` does)"
        );
        let anti_xray = match anti_xray {
            None => "",
            Some(AntiXray::Off) => "off",
            Some(AntiXray::Hides) => "1",
            Some(AntiXray::Fakes) => "2",
        };
        let container = GenericImage::new(PAPER_IMAGE, PAPER_TAG)
            .with_wait_for(WaitFor::message_on_stdout("Done ("))
            .with_env_var("HARNESS_ANTI_XRAY", anti_xray)
            .with_mapped_port(0, GAME_PORT.tcp())
            .with_host_config_modifier(|config| {
                config.publish_all_ports = Some(false);
                for binding in config
                    .port_bindings
                    .iter_mut()
                    .flat_map(|bindings| bindings.values_mut())
                    .flatten()
                    .flatten()
                {
                    binding.host_ip = Some("127.0.0.1".to_owned());
                }
            })
            .with_startup_timeout(STARTUP)
            .start()
            .await
            .expect("the Paper harness didn't start");
        let port = container
            .get_host_port_ipv4(GAME_PORT.tcp())
            .await
            .expect("the container's game port isn't published");
        Self {
            container,
            port,
            rcon: "rcon",
        }
    }

    /// Everything the server has written to its console so far.
    #[cfg(feature = "fault-injection")]
    pub(crate) async fn log(&self) -> String {
        let out = within("the server's log", self.container.stdout_to_vec())
            .await
            .expect("no log");
        String::from_utf8_lossy(&out).into_owned()
    }

    /// Freezes the server's container, or thaws it (`docker pause` and
    /// `unpause`): a server that answers nothing, whatever the bot sends,
    /// for a fate that must come late or never.
    #[cfg(feature = "fault-injection")]
    pub(crate) fn frozen(&self, frozen: bool) {
        let verb = if frozen { "pause" } else { "unpause" };
        let done = std::process::Command::new("docker")
            .args([verb, self.container.id()])
            .output()
            .expect("docker didn't run");
        assert!(
            done.status.success(),
            "docker {verb} failed: {}",
            String::from_utf8_lossy(&done.stderr)
        );
    }

    /// What's in a text file in the server's container.
    #[cfg(feature = "fault-injection")]
    pub(crate) async fn file(&self, path: &str) -> String {
        let read = self.container.exec(ExecCommand::new(["cat", path]));
        let mut result = within("a file's text", read)
            .await
            .expect("cat couldn't run");
        let stdout = result.stdout_to_vec().await.expect("no text");
        String::from_utf8_lossy(&stdout).into_owned()
    }

    /// The server's address, as a session connects to it.
    pub(crate) fn address(&self) -> ServerAddress {
        format!("127.0.0.1:{}", self.port).parse().unwrap()
    }

    /// Runs `command` through RCON and returns its output.
    pub(crate) async fn rcon(&self, command: &str) -> String {
        let mut result = within(
            "an RCON command",
            self.container.exec(ExecCommand::new([self.rcon, command])),
        )
        .await
        .expect("rcon-cli couldn't run");
        let stdout = result.stdout_to_vec().await.expect("no RCON output");
        String::from_utf8_lossy(&stdout).trim().to_owned()
    }
}

/// Awaits `future`, failing the test with `what` if it takes longer than
/// [`WITHIN`].
pub(crate) async fn within<F: Future>(what: &str, future: F) -> F::Output {
    tokio::time::timeout(WITHIN, future)
        .await
        .unwrap_or_else(|_| panic!("{what} didn't happen within {WITHIN:?}"))
}

/// A bot's ID; `n` tells bots apart.
pub(crate) fn bot(n: u8) -> BotId {
    format!("018bcfe5-6800-7bab-abab-abababababa{n:x}")
        .parse()
        .unwrap()
}

/// An offline account named `name`.
pub(crate) fn offline(name: &str) -> SessionCredentials {
    SessionCredentials::Offline {
        username: name.parse().unwrap(),
    }
}

/// An expiry for online credentials. Any will do: the adapter never reads it.
/// The tests don't depend on chrono, so the type is left to inference.
pub(crate) fn any_expiry<T: Default>() -> T {
    T::default()
}

/// Connects `bot_id` with `credentials` to `server`.
pub(crate) async fn connect(
    connector: &AzaleaConnector,
    server: &Server,
    bot_id: BotId,
    credentials: SessionCredentials,
) -> (McSession, McEvents) {
    connect_to(connector, server.address(), bot_id, credentials).await
}

/// [`connect`], to wherever the server is reached.
pub(crate) async fn connect_to(
    connector: &AzaleaConnector,
    server: ServerAddress,
    bot_id: BotId,
    credentials: SessionCredentials,
) -> (McSession, McEvents) {
    let params = ConnectParams {
        bot_id,
        server,
        credentials: credentials.into(),
        connect_timeout: CONNECT_TIMEOUT,
    };
    within("connect", connector.connect(params))
        .await
        .expect("no host thread for the session")
}

/// Waits for an event that satisfies `wanted`, skipping others, and returns
/// it. Fails the test if the session ends first or [`WITHIN`] runs out, and
/// shows the events it skipped.
pub(crate) async fn wait_for(
    events: &mut McEvents,
    what: &str,
    wanted: impl Fn(&SessionEvent) -> bool,
) -> SessionEvent {
    let mut skipped = Vec::new();
    let found = tokio::time::timeout(WITHIN, async {
        loop {
            match events.next().await {
                Some(event) if wanted(&event) => return Some(event),
                Some(event) => skipped.push(event),
                None => return None,
            }
        }
    })
    .await;
    let Ok(found) = found else {
        panic!("{what} didn't happen within {WITHIN:?}; the session sent {skipped:#?}");
    };
    found.unwrap_or_else(|| panic!("the session ended before {what}; it sent {skipped:#?}"))
}

/// Whether `event` is chat of `kind` with `text`, sent by `sender` (`None`
/// for a system message).
pub(crate) fn is_chat(
    event: &SessionEvent,
    kind: ChatKind,
    sender: Option<&str>,
    text: &str,
) -> bool {
    let SessionEvent::Chat(chat) = event else {
        return false;
    };
    chat_matches(chat, kind, sender, text)
}

fn chat_matches(chat: &IncomingChat, kind: ChatKind, sender: Option<&str>, text: &str) -> bool {
    chat.kind() == kind && chat.sender().map(ChatSender::name) == sender && chat.text() == text
}
