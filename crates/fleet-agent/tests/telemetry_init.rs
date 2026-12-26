//! `fleet_agent::telemetry::init`, which sets process-wide state: the global
//! subscriber, with the count of azalea's lines beside the log, and the `log`
//! bridge. One test, in its own binary.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use fleet_agent::config::{LogConfig, LogFilter, LogFormat};
use fleet_agent::telemetry::{TelemetryError, init, layer};
use fleet_testkit::log_buffer::LogBuffer;
use tracing_subscriber::layer::SubscriberExt;

fn config(filter: &str) -> LogConfig {
    LogConfig {
        format: LogFormat::Json,
        filter: LogFilter::try_from(filter).unwrap(),
    }
}

#[test]
fn init_installs_once_and_log_records_are_filtered_by_their_targets() {
    // `trace`, so the `log` crate's own maximum level lets every record reach
    // the bridge, and only the agent's filter decides.
    let held = init(&config("trace")).unwrap();
    let again = init(&config("trace")).map(|_| "a second one");
    assert_eq!(again, Err(TelemetryError::AlreadyInstalled));

    // The process's own subscriber counts azalea's lines. A record of the
    // `log` crate's says where it came from only in its fields, which nobody
    // looks at.
    tracing::error!(target: "azalea_client::packets", "held back");
    log::error!(target: "azalea_made_up_today", "held back");
    log::error!(target: "azalea_made_up_today", "held back");
    let capture = LogBuffer::default();
    let subscriber =
        tracing_subscriber::registry().with(layer(&config("info"), false, capture.clone()));
    tracing::subscriber::with_default(subscriber, || held.write_left());
    let counts: Vec<_> = capture
        .json_lines()
        .unwrap()
        .into_iter()
        .map(|line| (line["place"].clone(), line["count"].clone()))
        .collect();
    assert_eq!(
        counts,
        [
            ("azalea_client::packets".into(), 1.into()),
            ("other places".into(), 2.into()),
        ]
    );

    let capture = LogBuffer::default();
    let subscriber = tracing_subscriber::registry().with(layer(
        &config("trace,azalea_auth::certs=trace,tungstenite=trace"),
        false,
        capture.clone(),
    ));
    tracing::subscriber::with_default(subscriber, || {
        log::debug!(target: "azalea_auth::certs", "dropped by the azalea_auth cap");
        log::info!(target: "azalea_auth::certs", "kept at info");
        log::debug!(target: "reqwest::connect", "kept at debug");
        // tungstenite logs only through `log`; its frames are capped too
        // (ADR-0020, S56).
        log::trace!(target: "tungstenite::protocol", "dropped by the tungstenite cap");
        log::info!(target: "tungstenite::protocol", "a frame line kept at info");
    });

    let messages: Vec<(String, String)> = capture
        .json_lines()
        .unwrap()
        .into_iter()
        .map(|line| {
            (
                line["target"].as_str().unwrap().to_owned(),
                line["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        messages,
        [
            ("azalea_auth::certs".to_owned(), "kept at info".to_owned()),
            ("reqwest::connect".to_owned(), "kept at debug".to_owned()),
            (
                "tungstenite::protocol".to_owned(),
                "a frame line kept at info".to_owned()
            ),
        ]
    );
}
