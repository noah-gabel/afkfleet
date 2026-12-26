use core::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};

use fleet_testkit::log_buffer::LogBuffer;
use rstest::rstest;
use serde_json::Value;
use tokio::sync::oneshot;
use tokio::time::advance;
use tracing::subscriber::{DefaultGuard, set_default};
use tracing_subscriber::layer::SubscriberExt as _;

use super::*;
use crate::config::{LogConfig, LogFormat};
use crate::telemetry::layer;

const MESSAGE: &str = "azalea wrote lines the log holds back";

/// The agent's log with `filter` on this thread, as [`super::super::init`]
/// builds it: its lines, and what it holds back.
fn log(filter: &str) -> (LogBuffer, HeldLines, DefaultGuard) {
    let config = LogConfig {
        format: LogFormat::Json,
        filter: LogFilter::try_from(filter).unwrap(),
    };
    let buffer = LogBuffer::default();
    let held = HeldLines::default();
    let subscriber = tracing_subscriber::registry()
        .with(held.layer(&config.filter))
        .with(layer(&config, false, buffer.clone()));
    (buffer, held, set_default(subscriber))
}

/// What's counted for the target `target`, by level.
fn counted(held: &HeldLines, target: &str) -> Vec<(Level, u64)> {
    let places = held.lock();
    let mut counted: Vec<_> = (places.known.iter())
        .filter(|(place, _)| place.target == target)
        .map(|(place, count)| (place.level, count.since))
        .collect();
    counted.sort();
    counted
}

/// The lines about what's held back so far: each place's target, `None` for
/// the other places, and the count.
fn reported(log: &LogBuffer) -> Vec<(String, u64)> {
    log.lines_with(MESSAGE)
        .unwrap()
        .iter()
        .map(|line| {
            let place = line["place"].as_str().unwrap().to_owned();
            (place, line["count"].as_u64().unwrap())
        })
        .collect()
}

/// Logs one event at every level for `$target`, from inside a span.
macro_rules! probe {
    ($target:literal) => {
        tracing::trace!(target: $target, "a text of the server's");
        tracing::debug!(target: $target, "a text of the server's");
        tracing::info!(target: $target, "a text of the server's");
        tracing::warn!(target: $target, "a text of the server's");
        tracing::error!(target: $target, "a text of the server's");
    };
}

// --- Every line is written or counted ---

/// Whatever a filter says without azalea's name, nothing of azalea's is
/// written, a crate of its nobody knows yet included, and everything from
/// `warn` up is counted; azalea-registry's from `error` up, since it warns of
/// every tag that isn't vanilla's.
#[rstest]
#[case::info("info")]
#[case::debug("debug")]
#[case::trace("trace")]
#[case::a_span_directive("info,[mc_session]=trace")]
#[case::a_span_directive_alone("[mc_session]=trace")]
#[case::off("off")]
fn what_no_directive_names_is_counted_and_never_written(#[case] filter: &str) {
    let (log, held, _guard) = log(filter);

    tracing::error_span!("mc_session").in_scope(|| {
        probe!("azalea");
        probe!("azalea::connection");
        probe!("azalea_auth");
        probe!("azalea_client::plugins::connection");
        probe!("azalea_made_up_today::a_module");
        probe!("azalea_registry::holder::tags");
    });

    assert_eq!(log.text(), "", "{filter}");
    for target in [
        "azalea",
        "azalea::connection",
        "azalea_auth",
        "azalea_client::plugins::connection",
        "azalea_made_up_today::a_module",
    ] {
        assert_eq!(
            counted(&held, target),
            [(Level::ERROR, 1), (Level::WARN, 1)],
            "{filter}, {target}"
        );
    }
    assert_eq!(
        counted(&held, "azalea_registry::holder::tags"),
        [(Level::ERROR, 1)],
        "{filter}"
    );
    assert_eq!(held.lock().others.since, 0);
}

/// What a named target writes isn't held back, so it isn't counted; what it
/// has above its level is.
#[test]
fn a_named_targets_lines_are_written_and_not_counted() {
    let (log, held, _guard) = log("info,azalea_client=error,azalea_registry=warn");

    probe!("azalea_client::plugins::chat");
    probe!("azalea_registry::holder::tags");
    probe!("azalea_protocol::connect");

    let written: Vec<_> = log
        .json_lines()
        .unwrap()
        .iter()
        .map(|line| (line["target"].clone(), line["level"].clone()))
        .collect();
    assert_eq!(
        written,
        [
            ("azalea_client::plugins::chat".into(), "ERROR".into()),
            ("azalea_registry::holder::tags".into(), "WARN".into()),
            ("azalea_registry::holder::tags".into(), "ERROR".into()),
        ]
    );
    assert_eq!(
        counted(&held, "azalea_client::plugins::chat"),
        [(Level::WARN, 1)]
    );
    assert_eq!(counted(&held, "azalea_registry::holder::tags"), []);
    assert_eq!(
        counted(&held, "azalea_protocol::connect"),
        [(Level::ERROR, 1), (Level::WARN, 1)]
    );
}

/// Only azalea's lines are counted, whether the log writes them or not.
#[test]
fn nothing_but_azaleas_is_counted() {
    let (_log, held, _guard) = log("off");

    probe!("fleet_mc");
    probe!("hyper");
    let span = tracing::error_span!(target: "azalea_client", "a_span_is_no_line");
    span.in_scope(|| {});

    assert!(span.is_disabled(), "nobody asked for it");
    assert!(held.lock().known.is_empty());
    assert_eq!(held.lock().others.since, 0);
}

/// A field whose `Debug` and `Display` count how often it's formatted.
struct Counted<'a>(&'a AtomicUsize);

impl fmt::Debug for Counted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fetch_add(1, Ordering::SeqCst);
        f.write_str("counted")
    }
}

impl fmt::Display for Counted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// A line that's held back can be as long as a server makes it, and none of
/// it is ever put together.
#[test]
fn a_held_back_line_is_counted_and_never_formatted() {
    let formatted = AtomicUsize::new(0);
    let (log, held, _guard) = log("trace");
    let write = || {
        let text = Counted(&formatted);
        tracing::error!(target: "azalea_client::packets", text = ?text, "a text: {text}");
    };

    write();
    let held_back = formatted.load(Ordering::SeqCst);

    assert_eq!(held_back, 0);
    assert_eq!(log.text(), "");
    assert_eq!(
        counted(&held, "azalea_client::packets"),
        [(Level::ERROR, 1)]
    );

    // The same line, let through, is: so the count does count.
    let (_log, _held, _guard) = self::log("azalea_client=error");
    write();
    assert!(formatted.load(Ordering::SeqCst) > 0);
}

// --- The places ---

/// The places have a bound, and what's past it is counted all the same,
/// together. A place that's known stays one.
#[test]
fn a_place_too_many_is_counted_with_the_others() {
    let (log, held, _guard) = log("info");
    let place = |line| {
        Some(Place {
            target: "azalea_client",
            level: Level::ERROR,
            line: Some(line),
        })
    };
    let most = u32::try_from(MOST_PLACES).unwrap();
    for line in 0..most {
        held.count(place(line));
    }

    held.count(place(most));
    held.count(place(most + 1));
    held.count(place(0));
    held.write_left();

    assert_eq!(held.lock().known.len(), MOST_PLACES);
    let reported = reported(&log);
    assert_eq!(reported.len(), MOST_PLACES + 1);
    assert_eq!(reported[0], ("azalea_client".to_owned(), 2));
    assert_eq!(reported[MOST_PLACES], ("other places".to_owned(), 2));
}

/// Two lines of azalea's in one module are two places, and so is one line at
/// two levels.
#[test]
fn a_place_is_the_target_the_level_and_the_line() {
    let (_log, held, _guard) = log("info");

    tracing::warn!(target: "azalea_client", "one");
    tracing::warn!(target: "azalea_client", "another");
    probe!("azalea_client");

    assert_eq!(held.lock().known.len(), 4);
}

// --- The lines ---

/// Every field of the line but its place, level, line and count is the log's
/// own, and what azalea wrote isn't in it.
#[test]
fn a_line_says_where_how_loud_and_how_many_and_nothing_else() {
    let (log, held, _guard) = log("info");
    let line = line!() + 1;
    tracing::error!(target: "azalea_client::packets", text = "a text", "the server's words");

    held.write_left();

    let lines = log.json_lines().unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let written = lines[0].as_object().unwrap();
    assert_eq!(written["message"], MESSAGE);
    assert_eq!(written["level"], "INFO");
    assert_eq!(written["target"], "fleet_agent::telemetry::held");
    assert_eq!(written["place"], "azalea_client::packets");
    assert_eq!(written["place_level"], "ERROR");
    assert_eq!(written["place_line"], line);
    assert_eq!(written["count"], 1);
    let mut names: Vec<&str> = written.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "count",
            "level",
            "message",
            "place",
            "place_level",
            "place_line",
            "target",
            "timestamp"
        ]
    );
}

/// The other places have no level and no line.
#[test]
fn a_line_of_the_other_places_says_only_how_many() {
    let (log, held, _guard) = log("info");
    held.count(None);

    held.write_left();

    let lines = log.lines_with(MESSAGE).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["place"], "other places");
    assert_eq!(lines[0]["place_level"], Value::Null);
    assert_eq!(lines[0]["place_line"], Value::Null);
    assert_eq!(lines[0]["count"], 1);
}

/// What was written about is written about once.
#[test]
fn whats_left_is_written_once() {
    let (log, held, _guard) = log("info");
    tracing::error!(target: "azalea_client", "a line");

    held.write_left();
    held.write_left();

    assert_eq!(reported(&log), [("azalea_client".to_owned(), 1)]);
}

// --- The task ---

/// One line of azalea's, always from the same place.
fn flood(lines: usize) {
    for _ in 0..lines {
        tracing::error!(target: "azalea_client::packets", "a text of the server's");
    }
}

/// Lets the reporting task, which runs on this thread, do what it can now.
async fn settle() {
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
}

const PLACE: &str = "azalea_client::packets";

/// However many azalea writes, the log gets one line at once and one a
/// minute, each with how many came since the last.
#[tokio::test(start_paused = true)]
async fn a_flood_from_one_place_makes_a_line_at_once_and_one_a_minute() {
    let (log, held, _guard) = log("info");
    let span = Span::none();
    held.report_during(&span, async {
        settle().await;
        flood(100_000);
        settle().await;
        assert_eq!(reported(&log), [(PLACE.to_owned(), 100_000)]);

        flood(7);
        advance(Duration::from_millis(59_999)).await;
        settle().await;
        flood(1);
        settle().await;
        assert_eq!(reported(&log).len(), 1, "a minute isn't over yet");

        advance(Duration::from_millis(1)).await;
        settle().await;
        let two = [(PLACE.to_owned(), 100_000), (PLACE.to_owned(), 8)];
        assert_eq!(reported(&log), two);

        // Nothing new, no line; and a first one after a quiet time is at once.
        advance(Duration::from_secs(600)).await;
        settle().await;
        assert_eq!(reported(&log), two);
        flood(3);
        settle().await;
        assert_eq!(reported(&log).last(), Some(&(PLACE.to_owned(), 3)));
        assert_eq!(reported(&log).len(), 3);
    })
    .await;
}

/// One place's minute is its own: another's first line doesn't wait for it,
/// and its second waits for its own.
#[tokio::test(start_paused = true)]
async fn each_place_has_a_minute_of_its_own() {
    let (log, held, _guard) = log("info");
    let another = || tracing::warn!(target: "azalea_world", "another place's");
    held.report_during(&Span::none(), async {
        flood(1);
        settle().await;
        advance(Duration::from_secs(30)).await;
        flood(2);
        another();
        settle().await;
        let world = || "azalea_world".to_owned();
        assert_eq!(reported(&log), [(PLACE.to_owned(), 1), (world(), 1)]);

        another();
        advance(Duration::from_secs(30)).await;
        settle().await;
        assert_eq!(reported(&log).len(), 3);
        assert_eq!(reported(&log)[2], (PLACE.to_owned(), 2));

        advance(Duration::from_secs(30)).await;
        settle().await;
        assert_eq!(reported(&log).len(), 4);
        assert_eq!(reported(&log)[3], (world(), 1));
    })
    .await;
}

/// The end doesn't wait for a minute, and what's counted by then is written.
#[tokio::test(start_paused = true)]
async fn whats_left_when_the_work_ends_is_written() {
    let (log, held, _guard) = log("info");
    let (done, ended) = oneshot::channel();
    let before = Instant::now();

    let output = held
        .report_during(&Span::none(), async {
            flood(2);
            settle().await;
            flood(5);
            settle().await;
            done.send(()).unwrap();
            "the work's own"
        })
        .await;

    assert_eq!(output, "the work's own");
    assert_eq!(ended.await, Ok(()));
    assert_eq!(before.elapsed(), Duration::ZERO, "no wait");
    assert_eq!(
        reported(&log),
        [(PLACE.to_owned(), 2), (PLACE.to_owned(), 5)]
    );
    // And what comes after that, with [`HeldLines::write_left`].
    flood(1);
    held.write_left();
    assert_eq!(reported(&log).last(), Some(&(PLACE.to_owned(), 1)));
}

/// The lines belong to the agent's run, and so they're in its span.
#[tokio::test(start_paused = true)]
async fn the_lines_are_in_the_agents_span() {
    let (log, held, _guard) = log("info");
    let span = tracing::info_span!("agent", agent = "agent-1");

    held.report_during(&span, async {
        flood(1);
        settle().await;
    })
    .await;

    let lines = log.lines_with(MESSAGE).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["span"]["agent"], "agent-1");
}

/// The task is the work's: a caller that gives the work up leaves none
/// behind.
#[tokio::test(start_paused = true)]
async fn work_thats_given_up_ends_the_task() {
    let (log, held, _guard) = log("info");
    let reporting = held.clone();
    let mut work = JoinSet::new();
    work.spawn(async move {
        let forever = core::future::pending::<()>();
        reporting.report_during(&Span::none(), forever).await;
    });
    settle().await;

    work.shutdown().await;
    settle().await;
    flood(1);
    settle().await;

    assert_eq!(reported(&log), []);
}
