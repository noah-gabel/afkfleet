//! The log layer's filter: the operator's `[log] filter` with azalea's rules
//! on top (ADR-0011, ADR-0014; Plan.md P18.33).
//!
//! It's `(EnvFilter ∧ azalea cap ∧ the fixed caps) ∨ panic reports`:
//! - **`EnvFilter`** runs the operator's directives, as they are.
//! - **The azalea cap** writes none of azalea's lines, at any level: they can
//!   carry a server's text, a kick's text and the bot's own chat or command,
//!   of any length, and nothing bounds how many there are. Only a directive
//!   that names an azalea target lifts it, for that target and what's under
//!   it, to the directive's level: `azalea_client=warn` lets
//!   `azalea_client::plugins::…` through at `warn` and up, and `azalea=warn`
//!   every azalea crate. Of two that name a target, the longer decides, and of
//!   two equal ones the last, as in `EnvFilter`. A level without a target
//!   never lifts it, nor does a directive with a span or a field, whichever
//!   target it names: a cap can't be held to a span, and lifting it for one
//!   would let the target's lines through everywhere.
//! - **The fixed caps** keep `azalea_auth` at `info` whatever the filter
//!   says (its `trace` lines hold the chat-signing private key), and
//!   tungstenite's targets with it (ADR-0020, S56). fleet-startup applies
//!   them to every binary's filter.
//! - **Panic reports** always get through, since the default panic hook is
//!   gone (fleet-startup too).
//!
//! [`AzaleaRules`] hands the cap to fleet-startup's layer (ADR-0015).
//! A line the cap holds back is never formatted. [`HeldBack`] says which of
//! them are counted, for [`held`](super::held): so from `warn` up, each of
//! azalea's lines is either written or counted (but azalea-registry's
//! warnings, which are neither, and a line of a named target that the
//! operator's own directives drop again).

use fleet_startup::telemetry::FilterRules;
use tracing::Metadata;
use tracing_subscriber::filter::{LevelFilter, Targets};

use crate::config::LogFilter;

/// The prefix of every azalea crate's target.
const AZALEA: &str = "azalea";

/// The prefix of azalea-registry's targets. It warns of every tag a server
/// sends that vanilla doesn't have, as a server with a data pack does at every
/// join: nothing to know of, so those lines aren't even counted.
const AZALEA_REGISTRY: &str = "azalea_registry";

/// Whether `target` is one of azalea's. It goes by the prefix alone, as the
/// filter's directives do: what only begins like azalea's is held back too,
/// never let through.
pub(super) fn is_azaleas(target: &str) -> bool {
    target.starts_with(AZALEA)
}

/// The agent's additions to fleet-startup's filter: the azalea cap and the
/// startup warning.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AzaleaRules;

impl FilterRules for AzaleaRules {
    /// None: the cap alone decides on azalea's lines.
    fn env_defaults(&self, _filter: &LogFilter) -> Option<String> {
        None
    }

    fn cap(&self, filter: &LogFilter) -> Targets {
        azalea_cap(filter)
    }

    fn warn_at_startup(&self, filter: &LogFilter) {
        warn_if_azalea_is_named(filter);
    }
}

/// Nothing for every azalea target, but the ones a directive names without a
/// span or a field: they get its level.
fn azalea_cap(filter: &LogFilter) -> Targets {
    let named = filter.directives().iter().filter_map(|directive| {
        let target = directive.target.as_ref().filter(|_| !directive.scoped)?;
        is_azaleas(target).then(|| (target.clone(), directive.level))
    });
    Targets::new()
        .with_default(LevelFilter::TRACE)
        .with_target(AZALEA, LevelFilter::OFF)
        .with_targets(named)
}

/// Which of azalea's lines are counted: from `warn` up (azalea-registry's
/// from `error` up) the ones the cap holds back.
#[derive(Debug, Clone)]
pub(super) struct HeldBack {
    /// What there is to know of.
    worth_counting: Targets,
    /// What's written.
    written: Targets,
}

impl HeldBack {
    /// By the log with `filter`.
    pub(super) fn by(filter: &LogFilter) -> Self {
        Self {
            worth_counting: Targets::new()
                .with_target(AZALEA, LevelFilter::WARN)
                .with_target(AZALEA_REGISTRY, LevelFilter::ERROR),
            written: azalea_cap(filter),
        }
    }

    /// Whether the event at `metadata`'s callsite is counted.
    pub(super) fn counts(&self, metadata: &Metadata<'_>) -> bool {
        let (target, level) = (metadata.target(), metadata.level());
        metadata.is_event()
            && self.worth_counting.would_enable(target, level)
            && !self.written.would_enable(target, level)
    }
}

/// Whether the operator's filter names an azalea target at any level: then
/// its lines may be written. `off` names one to have nothing of it.
pub(crate) fn names_azalea(filter: &LogFilter) -> bool {
    filter.directives().iter().any(|directive| {
        directive.target.as_deref().is_some_and(is_azaleas) && directive.level > LevelFilter::OFF
    })
}

/// Logs one warning when the operator's filter names an azalea target.
pub(crate) fn warn_if_azalea_is_named(filter: &LogFilter) {
    if names_azalea(filter) {
        tracing::warn!(
            "the log filter names an azalea target: azalea's own lines can print what servers, \
             players and the bot itself write, of any length and as often as a server makes \
             them, so use such a directive only while you look for a fault (one with a span or a \
             field writes none of them)"
        );
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use fleet_testkit::log_buffer::LogBuffer;
    use rstest::rstest;
    use tracing_subscriber::layer::SubscriberExt;

    use super::*;
    use crate::config::{LogConfig, LogFormat};
    use crate::telemetry::{PANIC_TARGET, layer};

    /// Logs one event at every level for `$target`.
    macro_rules! probe {
        ($target:literal) => {
            tracing::trace!(target: $target, "probe");
            tracing::debug!(target: $target, "probe");
            tracing::info!(target: $target, "probe");
            tracing::warn!(target: $target, "probe");
            tracing::error!(target: $target, "probe");
        };
    }

    /// The targets every case is checked for, in this order: azalea-registry's
    /// is the one its tag warnings log under, the one after it its packet
    /// reader's, and the last is made up, for a crate azalea may have
    /// tomorrow.
    const TARGETS: [&str; 9] = [
        "fleet_agent",
        "azalea",
        "azalea_client::disconnect",
        "azalea_protocol",
        "azalea_auth",
        "azalea_auth::certs",
        "azalea_registry::holder::tags",
        "azalea_client::plugins::connection",
        "azalea_made_up_today::a_module",
    ];

    fn probe_all() {
        probe!("fleet_agent");
        probe!("azalea");
        probe!("azalea_client::disconnect");
        probe!("azalea_protocol");
        probe!("azalea_auth");
        probe!("azalea_auth::certs");
        probe!("azalea_registry::holder::tags");
        probe!("azalea_client::plugins::connection");
        probe!("azalea_made_up_today::a_module");
    }

    fn config(filter: &str) -> LogConfig {
        LogConfig {
            format: LogFormat::Json,
            filter: LogFilter::try_from(filter).unwrap(),
        }
    }

    /// Runs `emit` under the agent's layer with `filter`, and returns the
    /// most verbose level that got through for each probe target (`OFF` for
    /// none).
    fn most_verbose(filter: &str, emit: impl FnOnce()) -> [LevelFilter; 9] {
        let capture = LogBuffer::default();
        let subscriber =
            tracing_subscriber::registry().with(layer(&config(filter), false, capture.clone()));
        tracing::subscriber::with_default(subscriber, emit);

        let mut seen: BTreeMap<String, LevelFilter> = BTreeMap::new();
        for line in capture.json_lines().unwrap() {
            if line["message"] != "probe" {
                continue;
            }
            let target = line["target"].as_str().unwrap().to_owned();
            let level: LevelFilter = line["level"].as_str().unwrap().parse().unwrap();
            let entry = seen.entry(target).or_insert(LevelFilter::OFF);
            *entry = (*entry).max(level);
        }
        TARGETS.map(|target| seen.get(target).copied().unwrap_or(LevelFilter::OFF))
    }

    /// `level` for the agent's own target, and nothing of azalea's.
    fn only(level: LevelFilter) -> [LevelFilter; 9] {
        let mut expected = [OFF; 9];
        expected[0] = level;
        expected
    }

    const OFF: LevelFilter = LevelFilter::OFF;
    const ERROR: LevelFilter = LevelFilter::ERROR;
    const WARN: LevelFilter = LevelFilter::WARN;
    const INFO: LevelFilter = LevelFilter::INFO;
    const DEBUG: LevelFilter = LevelFilter::DEBUG;
    const TRACE: LevelFilter = LevelFilter::TRACE;

    /// Without azalea's name in it, no filter writes a line of azalea's.
    #[rstest]
    #[case::the_default("info", INFO)]
    #[case::warn("warn", WARN)]
    #[case::error("error", ERROR)]
    #[case::debug("debug", DEBUG)]
    #[case::trace("trace", TRACE)]
    #[case::off("off", OFF)]
    #[case::another_target("info,fleet_agent=trace", TRACE)]
    // `EnvFilter` matches by prefix: such a directive speaks for azalea's
    // targets too, but it doesn't name one.
    #[case::what_azaleas_begin_with("info,azal=trace", INFO)]
    #[case::a_span("info,[mc_session]=trace", INFO)]
    fn a_filter_that_names_no_azalea_target_writes_none_of_its_lines(
        #[case] filter: &str,
        #[case] own: LevelFilter,
    ) {
        assert_eq!(most_verbose(filter, probe_all), only(own), "{filter}");
        assert!(!names_azalea(&LogFilter::try_from(filter).unwrap()));
    }

    /// A directive that names an azalea target writes that one's lines and
    /// what's under it, at its level and above, and nothing else of azalea's.
    #[rstest]
    #[case::every_crate(
        "info,azalea=error",
        [INFO, ERROR, ERROR, ERROR, ERROR, ERROR, ERROR, ERROR, ERROR]
    )]
    #[case::every_crate_at_trace(
        "trace,azalea=trace",
        [TRACE, TRACE, TRACE, TRACE, INFO, INFO, TRACE, TRACE, TRACE]
    )]
    #[case::one_crate(
        "info,azalea_client=debug",
        [INFO, OFF, DEBUG, OFF, OFF, OFF, OFF, DEBUG, OFF]
    )]
    #[case::one_crate_alone(
        "azalea_client=debug",
        [OFF, OFF, DEBUG, OFF, OFF, OFF, OFF, DEBUG, OFF]
    )]
    #[case::one_module(
        "trace,azalea_client::plugins=warn",
        [TRACE, OFF, OFF, OFF, OFF, OFF, OFF, WARN, OFF]
    )]
    #[case::the_packet_reader(
        "info,azalea_client::plugins::connection=trace",
        [INFO, OFF, OFF, OFF, OFF, OFF, OFF, TRACE, OFF]
    )]
    #[case::azalea_registry(
        "info,azalea_registry::holder=info",
        [INFO, OFF, OFF, OFF, OFF, OFF, INFO, OFF, OFF]
    )]
    #[case::one_nobody_knows_yet(
        "info,azalea_made_up_today=warn",
        [INFO, OFF, OFF, OFF, OFF, OFF, OFF, OFF, WARN]
    )]
    // Its `trace` lines hold a key, whoever asks for them.
    #[case::azalea_auth(
        "azalea_auth=trace",
        [OFF, OFF, OFF, OFF, INFO, INFO, OFF, OFF, OFF]
    )]
    #[case::a_module_of_azalea_auths(
        "info,azalea_auth::certs=trace",
        [INFO, OFF, OFF, OFF, OFF, INFO, OFF, OFF, OFF]
    )]
    #[case::the_longer_name_decides(
        "azalea=debug,azalea_client=error,azalea_client::plugins=off",
        [OFF, DEBUG, ERROR, DEBUG, INFO, INFO, DEBUG, OFF, DEBUG]
    )]
    #[case::the_last_of_two_equal_ones_decides(
        "info,azalea_client=trace,azalea_client=error",
        [INFO, OFF, ERROR, OFF, OFF, OFF, OFF, ERROR, OFF]
    )]
    fn a_directive_that_names_an_azalea_target_writes_its_lines(
        #[case] filter: &str,
        #[case] expected: [LevelFilter; 9],
    ) {
        assert_eq!(most_verbose(filter, probe_all), expected, "{filter}");
        assert!(names_azalea(&LogFilter::try_from(filter).unwrap()));
    }

    /// The most verbose directives with a span or a field, for any target and
    /// for azalea's, inside such a span and on such an event. In a span the
    /// first one matches, `EnvFilter` lets everything through, as the agent's
    /// own lines show, and the cap still writes nothing of azalea's. The
    /// others match no span at all, since azalea's are held back as well.
    #[rstest]
    #[case::any_targets("[a_span]=trace", TRACE)]
    #[case::azaleas("info,azalea[a_span]=trace", INFO)]
    #[case::one_crates("info,azalea_client[a_span]=trace", INFO)]
    #[case::a_fields("info,azalea_client[{bot}]=trace", INFO)]
    fn a_directive_with_a_span_or_a_field_writes_none_of_azaleas_lines(
        #[case] filter: &str,
        #[case] own: LevelFilter,
    ) {
        let inside = most_verbose(filter, || {
            // azalea's own span and one of the agent's: a directive with a
            // target is for the spans of that target.
            let azaleas = tracing::error_span!(target: "azalea_client", "a_span", bot = 1);
            let agents = tracing::error_span!("a_span", bot = 1);
            azaleas.in_scope(|| {
                agents.in_scope(|| {
                    probe_all();
                    tracing::error!(target: "azalea_client::disconnect", bot = 1, "probe");
                });
            });
        });

        assert_eq!(inside[0], own, "{filter}");
        assert_eq!(inside[1..], [OFF; 8], "{filter}");
        let outside = most_verbose(filter, probe_all);
        assert_eq!(outside[1..], [OFF; 8], "{filter}");
    }

    #[rstest]
    #[case::everything_off("off")]
    #[case::panic_target_off("warn,afkfleet::panic=off")]
    #[case::no_global_level("azalea_client=debug")]
    fn panic_reports_always_get_through(#[case] filter: &str) {
        let capture = LogBuffer::default();
        let subscriber =
            tracing_subscriber::registry().with(layer(&config(filter), false, capture.clone()));
        tracing::subscriber::with_default(subscriber, || {
            tracing::error!(target: PANIC_TARGET, "probe");
        });

        let lines = capture.json_lines().unwrap();
        assert_eq!(lines.len(), 1, "{filter}");
        assert_eq!(lines[0]["target"], PANIC_TARGET);
    }

    /// Whoever lets azalea's lines into the log is told what they can hold,
    /// whatever the level: at `error` they can hold as much as at `trace`.
    #[rstest]
    #[case::none("debug", false)]
    #[case::another_target("info,fleet_mc=trace", false)]
    #[case::a_span("info,[mc_session]=trace", false)]
    #[case::azalea("info,azalea=info", true)]
    #[case::a_crate("info,azalea_client=trace", true)]
    #[case::a_module("info,azalea_client::plugins::connection=debug", true)]
    #[case::azalea_registry("info,azalea_registry=warn", true)]
    #[case::at_warn("info,azalea_client=warn", true)]
    #[case::at_error("info,azalea_client=error", true)]
    #[case::with_a_span("info,azalea_client[a_span]=error", true)]
    #[case::with_a_field("info,azalea[{bot}]=error", true)]
    #[case::one_nobody_knows_yet("info,azalea_made_up_today=error", true)]
    #[case::to_have_nothing_of_it("info,azalea=off", false)]
    fn the_startup_warning_comes_for_every_named_azalea_target(
        #[case] filter: &str,
        #[case] warned: bool,
    ) {
        let capture = LogBuffer::default();
        let subscriber =
            tracing_subscriber::registry().with(layer(&config("info"), false, capture.clone()));
        tracing::subscriber::with_default(subscriber, || {
            AzaleaRules.warn_at_startup(&LogFilter::try_from(filter).unwrap());
        });

        let lines = capture.json_lines().unwrap();
        assert_eq!(lines.len(), usize::from(warned), "{filter}: {lines:?}");
        if warned {
            assert_eq!(lines[0]["level"], "WARN");
            let message = lines[0]["message"].as_str().unwrap();
            assert!(message.contains("names an azalea target"), "{message}");
            assert!(
                message.contains("servers, players and the bot itself write, of any length"),
                "{message}"
            );
            // Whoever asked for a span's lines gets none, and is told.
            assert!(
                message.contains("one with a span or a field writes none"),
                "{message}"
            );
        }
    }
}
