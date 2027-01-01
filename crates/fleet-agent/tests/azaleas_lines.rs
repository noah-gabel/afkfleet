//! azalea's own lines and the agent's log, with the real connector on its
//! host thread (Plan.md P18.33). One test, in its own binary: azalea writes
//! from a thread of its own, so the subscriber is the whole process's.
//!
//! It talks to `127.0.0.1` only, where nobody listens, so it runs in real
//! time, with a bound on every wait.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use core::time::Duration;
use std::net::TcpListener;

use fleet_agent::config::{LogConfig, LogFilter, LogFormat};
use fleet_agent::telemetry::{HeldLines, layer};
use fleet_core::disconnect::ConnectFailure;
use fleet_core::mc::{
    ConnectParams, MinecraftConnector as _, SessionCredentials, SessionEvent, SessionEvents as _,
    SessionHandle as _,
};
use fleet_core::net::TargetPolicy;
use fleet_mc::{AzaleaConnector, McConfig};
use fleet_testkit::log_buffer::LogBuffer;
use tokio::time::timeout;
use tracing::Span;
use tracing_subscriber::layer::SubscriberExt as _;

/// The upper bound for waits that only run out when the test fails.
const WITHIN: Duration = Duration::from_secs(30);

/// A loopback port nobody listens on.
fn closed_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// Connects a bot to a server that isn't there.
async fn refused() {
    let connector =
        AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked);
    let params = ConnectParams {
        bot_id: "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
        server: format!("127.0.0.1:{}", closed_port()).parse().unwrap(),
        credentials: SessionCredentials::Offline {
            username: "AfkBot1".parse().unwrap(),
        }
        .into(),
        // Being refused takes about 2 s on Windows.
        connect_timeout: Duration::from_secs(15),
    };
    let (session, mut events) = timeout(WITHIN, connector.connect(params))
        .await
        .unwrap()
        .unwrap();

    let event = timeout(WITHIN, events.next()).await.unwrap();

    assert_eq!(
        event,
        Some(SessionEvent::ConnectionFailed(ConnectFailure::Refused))
    );
    timeout(WITHIN, session.disconnect()).await.unwrap();
}

/// azalea warns of a connection that failed. The agent's log has that as a
/// count of the place, and nothing of azalea's own.
#[tokio::test]
async fn what_azalea_says_of_a_refused_connection_is_in_the_log_as_a_count_alone() {
    let config = LogConfig {
        format: LogFormat::Json,
        filter: LogFilter::try_from("debug").unwrap(),
    };
    let log = LogBuffer::default();
    let held = HeldLines::default();
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry()
            .with(held.layer(&config.filter))
            .with(layer(&config, false, log.clone())),
    )
    .unwrap();

    held.report_during(&Span::none(), refused()).await;

    let lines = log.json_lines().unwrap();
    let azaleas: Vec<_> = (lines.iter())
        .filter(|line| line["target"].as_str().unwrap().starts_with("azalea"))
        .collect();
    assert!(azaleas.is_empty(), "{azaleas:?}");
    let counts: Vec<_> = (log.lines_with("azalea wrote lines the log holds back"))
        .unwrap()
        .iter()
        .map(|line| {
            let field = |name: &str| line[name].as_str().map(str::to_owned);
            (field("place"), field("place_level"), line["count"].as_u64())
        })
        .collect();
    assert_eq!(
        counts,
        [(
            Some("azalea_client::plugins::join".to_owned()),
            Some("WARN".to_owned()),
            Some(1)
        )]
    );
}
