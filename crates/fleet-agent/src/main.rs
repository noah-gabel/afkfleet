//! `afkfleet-agent`: runs afkfleet's Minecraft AFK bots (Plan.md Phase 5).
//!
//! This binary only wires the library together (ADR-0014):
//! 1. It parses the command line and loads the config, before any async
//!    runtime exists, since loading reads a file.
//! 2. Errors up to here can't be logged yet: they go to stderr as plain
//!    text, and the agent exits with 1.
//! 3. It sets up logging, with the count of azalea's lines the log holds back
//!    (Plan.md P18.33), installs the aws-lc-rs TLS provider, loads and
//!    checks a managed agent's identity (P10.7), installs the Prometheus
//!    recorder (before the fleet registers its metrics), binds `[metrics]
//!    bind` when it's set (P12.4), and runs
//!    the fleet on a multi-threaded tokio runtime, with fleet-mc's
//!    `AzaleaConnector` as the connector and the diagnostics. SIGTERM and
//!    SIGINT (Ctrl+C and Ctrl+Break on Windows) shut it down gracefully.
//! 4. Its last log line, "the agent stopped", carries the exit code.
//!
//! `afkfleet-agent enroll` loads the same config (it must have
//! `[control_plane]`), reads the enrollment bundle from stdin, logs to
//! stderr and runs [`enroll`] on a current-thread runtime (P10.3).
//!
//! `afkfleet-agent healthcheck` loads the same config, checks its heartbeat
//! file and prints one line, without logging; it exits only 0 or 1, since
//! Docker reserves 2 for healthchecks.

use core::fmt::Display;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::SystemTime;

use clap::Parser as _;
use fleet_agent::cli::{self, Cli, Command};
use fleet_agent::config::{self, AgentConfig, AgentMode, ControlPlaneConfig};
use fleet_agent::enroll::bundle::stdin_bundle;
use fleet_agent::enroll::key::OsRandom;
use fleet_agent::enroll::{Enrollment, enroll};
use fleet_agent::healthcheck;
use fleet_agent::heartbeat::FileHeartbeat;
use fleet_agent::managed::identity::ManagedIdentity;
use fleet_agent::managed::link::LinkTimings;
use fleet_agent::metrics_endpoint::Endpoint;
use fleet_agent::run::{Exit, Managed, Outcome, RUNTIME_SHUTDOWN, RunParts, agent_span, run};
use fleet_agent::signals::OsSignals;
use fleet_agent::telemetry::{self, HeldLines, LogOutput};
use fleet_core::enrollment::EnrollmentBundle;
use fleet_core::value::AgentName;
use fleet_mc::AzaleaConnector;
use metrics_exporter_prometheus::PrometheusBuilder;
use rustls::pki_types::UnixTime;
use tokio::net::TcpListener;
use tracing::{Span, error};

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            // clap's own output: usage errors exit 2 (1 for `healthcheck`),
            // `--help` and `--version` 0. A failed write has nowhere to be
            // reported.
            let _ = error.print();
            return ExitCode::from(cli::exit_code(&error, std::env::args_os()));
        }
    };
    match cli.command {
        Command::Run { config } => run_agent(&config),
        Command::Enroll { config } => enroll_agent(&config),
        Command::Healthcheck { config } => check_health(&config),
    }
}

/// `afkfleet-agent enroll`: the bundle from stdin, then the enrollment on a
/// current-thread runtime with the OS's randomness. Logs go to stderr: stdout
/// carries the result.
fn enroll_agent(path: &Path) -> ExitCode {
    let config = match config::load(path) {
        Ok(config) => config,
        Err(error) => return fail_early(&error),
    };
    let AgentMode::ControlPlane(plane) = &config.mode else {
        return fail_early(
            &"enroll needs a config with [control_plane]; a [standalone] agent isn't enrolled",
        );
    };
    // A plain read, before any runtime exists.
    let bundle = match stdin_bundle() {
        Ok(bundle) => bundle,
        Err(error) => return fail_early(&error),
    };
    let held = match telemetry::init_on(&config.log, LogOutput::Stderr) {
        Ok(held) => held,
        Err(error) => return fail_early(&error),
    };
    let exit = start_enrollment(&config.name, plane, bundle);
    // No bot runs here, so there's nothing of azalea's to expect.
    held.write_left();
    exit
}

/// Installs the TLS provider and enrolls with `bundle`.
fn start_enrollment(
    name: &AgentName,
    plane: &ControlPlaneConfig,
    bundle: EnrollmentBundle,
) -> ExitCode {
    if rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .is_err()
    {
        return fail_early(&"a TLS crypto provider is already installed");
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            return fail_early(&format_args!("the async runtime can't be built: {error}"));
        }
    };
    let exit = enroll(
        Enrollment {
            plane,
            name,
            bundle,
        },
        &OsRandom,
        &runtime,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    ExitCode::from(exit.code())
}

/// `afkfleet-agent healthcheck`: one line on stdout, exit 0 or 1. A config
/// that can't be loaded is reported as `run` reports it, with exit 1.
fn check_health(path: &Path) -> ExitCode {
    let config = match config::load(path) {
        Ok(config) => config,
        Err(error) => return fail_early(&error),
    };
    let health = healthcheck::check(&config.heartbeat_file, SystemTime::now());
    // A failed write to stdout has nowhere else to go; the exit code still
    // tells Docker.
    let _ = writeln!(std::io::stdout().lock(), "{health}");
    ExitCode::from(health.exit_code())
}

/// `afkfleet-agent run`.
fn run_agent(path: &Path) -> ExitCode {
    let config = match config::load(path) {
        Ok(config) => config,
        Err(error) => return fail_early(&error),
    };
    let held = match telemetry::init(&config.log) {
        Ok(held) => held,
        Err(error) => return fail_early(&error),
    };
    let span = agent_span(&config.name);
    let outcome = start(config, &span, &held);
    // Last of all "the agent stopped": before it, what azalea's threads wrote
    // while the runtime shut down.
    span.in_scope(|| {
        held.write_left();
        outcome.log();
    });
    ExitCode::from(outcome.exit.code())
}

/// Installs what the fleet needs and runs it. Each startup error is logged
/// once, at `error`, in `span`. While the agent runs, the lines about what
/// azalea wrote come from `held`.
fn start(config: AgentConfig, span: &Span, held: &HeldLines) -> Outcome {
    if rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .is_err()
    {
        return cant_start(span, &"a TLS crypto provider is already installed");
    }
    // A managed agent's identity: read and checked once, before any runtime,
    // as plain file IO (ADR-0019, S68). Any problem is a startup error.
    let identity = match &config.mode {
        AgentMode::ControlPlane(plane) => match ManagedIdentity::load(plane, UnixTime::now()) {
            Ok(identity) => {
                span.in_scope(|| identity.log_loaded());
                Some(identity)
            }
            Err(error) => return cant_start(span, &error),
        },
        AgentMode::Standalone(_) => None,
    };
    // The fleet registers its metrics in the recorder installed when it's
    // built, so this comes first. Its handle renders `GET /metrics` (P12.4).
    // Without histograms the recorder needs no upkeep, and no idle timeout
    // is set: it would drop the series still at 0.
    let render = match PrometheusBuilder::new().install_recorder() {
        Ok(render) => render,
        Err(error) => {
            return cant_start(
                span,
                &format_args!("the metrics recorder can't be installed: {error}"),
            );
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            return cant_start(
                span,
                &format_args!("the async runtime can't be built: {error}"),
            );
        }
    };
    let (seed, reconnect) = match (getrandom::u64(), getrandom::u64()) {
        (Ok(seed), Ok(reconnect)) => (seed, reconnect),
        (Err(error), _) | (_, Err(error)) => {
            return cant_start(
                span,
                &format_args!("the OS's random source failed: {error}"),
            );
        }
    };
    let managed = identity.map(|identity| Managed {
        identity,
        seed: reconnect,
        timings: LinkTimings::default(),
    });
    // Standalone dials what the operator configured; managed only public
    // addresses and the listed private ones (ADR-0019, S46, S69).
    let connector = AzaleaConnector::new(&config.mc).with_targets(config.mode.target_policy());
    let heartbeat = FileHeartbeat::new(config.heartbeat_file.clone());
    let outcome = runtime.block_on(async {
        // Inside the runtime, which tokio's signal handling needs, and before
        // the fleet starts, so an early signal isn't lost.
        let signals = match OsSignals::install() {
            Ok(signals) => signals,
            Err(error) => {
                return cant_start(
                    span,
                    &format_args!("the signal handlers can't be installed: {error}"),
                );
            }
        };
        // Binding a local address doesn't wait on anything remote.
        let metrics = match config.metrics {
            Some(bind) => match TcpListener::bind(bind).await {
                Ok(listener) => Some(Endpoint { listener, render }),
                Err(error) => {
                    return cant_start(span, &format_args!("can't listen on {bind}: {error}"));
                }
            },
            None => None,
        };
        let agent = run(RunParts {
            config,
            connector: Arc::new(connector.clone()),
            diagnostics: connector,
            signals,
            heartbeat,
            anchor: chrono::Utc::now(),
            seed,
            managed,
            metrics,
        });
        // Boxed for its size: clippy's `large_futures`.
        Box::pin(held.report_during(span, agent)).await
    });
    runtime.shutdown_timeout(RUNTIME_SHUTDOWN);
    outcome
}

/// Logs a startup error once, at `error`, as the run does its own.
fn cant_start(span: &Span, error: &dyn Display) -> Outcome {
    span.in_scope(|| error!(%error, "the agent can't start"));
    Outcome::startup_failed()
}

/// Reports an error that happened before logging was set up: plainly, on
/// stderr. Returns the startup error's exit code.
fn fail_early(error: &dyn Display) -> ExitCode {
    // A failed write to stderr has nowhere else to go.
    let _ = writeln!(std::io::stderr().lock(), "afkfleet-agent: {error}");
    ExitCode::from(Exit::StartupFailed.code())
}

// That each command which connects anywhere installs aws-lc-rs first (ADR-0064): with
// `ring` compiled in beside it, rustls has no provider of its own to fall back on.
#[cfg(test)]
mod tests {
    use std::sync::mpsc::sync_channel;
    use std::time::Duration;

    use fleet_agent::enroll::pin::fingerprint;
    use fleet_testkit::jail::in_jail;
    use fleet_testkit::tls::{Installed, installed_provider};
    use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair, PKCS_ED25519};
    use rustls::pki_types::PrivatePkcs8KeyDer;
    use secrecy::{ExposeSecret as _, SecretString};

    use super::*;

    /// A bound on a wait that normally takes no time.
    const PATIENCE: Duration = Duration::from_secs(60);

    /// A managed agent's config, its files in `dir`, which holds none of them.
    fn managed(dir: &Path, url: &str) -> AgentConfig {
        let path = dir.join("agent.toml");
        let file = |name: &str| dir.join(name).display().to_string();
        std::fs::write(
            &path,
            format!(
                "name = \"agent-1\"\n[control_plane]\nurl = \"{url}\"\nca_cert_file = '{}'\n\
                 cert_file = '{}'\nkey_file = '{}'\n",
                file("ca.crt"),
                file("agent.crt"),
                file("agent.key"),
            ),
        )
        .unwrap();
        config::load(&path).unwrap()
    }

    /// A CA certificate, as the server's `pki init` makes one.
    fn ca() -> rcgen::Certificate {
        let der = fleet_core::pki::ed25519_pkcs8(&[1; 32]);
        let key = KeyPair::from_pkcs8_der_and_sign_algo(
            &PrivatePkcs8KeyDer::from(der.expose_secret().as_slice()),
            &PKCS_ED25519,
        )
        .unwrap();
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        params.self_signed(&key).unwrap()
    }

    /// The identity is read before there's a runtime that could connect, and
    /// there is none here: the start ends at it.
    #[test]
    fn a_run_installs_aws_lc_rs_before_it_could_connect() {
        in_jail(|jail| {
            let config = managed(jail.directory(), "https://127.0.0.1:7443");
            let before = installed_provider();

            let outcome = start(config, &Span::none(), &HeldLines::default());

            assert_eq!(before, Installed::Nothing);
            assert_eq!(outcome.exit, Exit::StartupFailed);
            assert_eq!(installed_provider(), Installed::AwsLcRs);
        });
    }

    #[test]
    fn an_enrollment_has_aws_lc_rs_installed_when_it_connects() {
        in_jail(|jail| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("https://{}", listener.local_addr().unwrap());
            let config = managed(jail.directory(), &url);
            let AgentMode::ControlPlane(plane) = &config.mode else {
                panic!("not a managed agent's config");
            };
            let ca = ca();
            std::fs::write(&plane.ca_cert_file, ca.pem()).unwrap();
            // The agent takes a secret file only when no other user can read it.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                std::fs::set_permissions(
                    &plane.ca_cert_file,
                    std::fs::Permissions::from_mode(0o600),
                )
                .unwrap();
            }
            let token = SecretString::from(format!("afk_et_{}", "TOKEN".repeat(8) + "TOK"));
            let bundle = EnrollmentBundle::new(token, fingerprint(ca.der())).unwrap();
            let (saw, seen) = sync_channel(1);
            std::thread::spawn(move || {
                // Hung up on at once: the enrollment ends with it.
                let _client = listener.accept().unwrap();
                saw.send(installed_provider()).unwrap();
            });

            let exit = start_enrollment(&config.name, plane, bundle);

            assert_ne!(exit, ExitCode::SUCCESS);
            assert_eq!(seen.recv_timeout(PATIENCE), Ok(Installed::AwsLcRs));
        });
    }
}
