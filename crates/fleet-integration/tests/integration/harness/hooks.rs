//! How long a case's scripts ran, read from the runner's own lines
//! (ADR-0057): each hook's time, the most in any one second, and why a
//! script stopped.
//!
//! The live cases run a script's hooks on the real agent, against a hook's
//! real time ([`limits::HOOK_TIME`], and [`limits::TIME_PER_SECOND`] in any
//! one second). A script that hits one stops for good, and a case then
//! only sees that nothing more happens. So every case on the Paper harness
//! prints [`HookTimes`] as a `HOOKS` line at its end, and a wait that gives
//! up says why the script stopped ([`stops`]).
//!
//! Nothing here is asserted: how long a hook takes is the machine's. The
//! line is there to be read, in a run that passed too.

use core::fmt;
use core::time::Duration;

use chrono::{DateTime, Utc};
use fleet_core::script::limits;
use serde_json::Value;

/// The runner's line for a hook that ran, with `hook` and `took_us`.
const RAN: &str = "a hook of the bot's script ran";
/// The runner's line for the error a script stopped with.
const WHY_STOPPED: &str = "why the script stopped";

/// The hooks of a case's scripts, as the runner timed them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HookTimes {
    /// How many ran.
    pub(crate) ran: usize,
    /// The middle one's time.
    pub(crate) median: Duration,
    /// The slowest one's time, and which hook it was.
    pub(crate) slowest: (Duration, String),
    /// The most time the hooks that ended within any one second took
    /// together, by the lines' own times.
    pub(crate) busiest_second: Duration,
}

impl fmt::Display for HookTimes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} hooks ran: median {} µs, slowest {} µs ({}) of a hook's {}; the most in one second {} µs of {}",
            self.ran,
            self.median.as_micros(),
            self.slowest.0.as_micros(),
            self.slowest.1,
            limits::HOOK_TIME.as_micros(),
            self.busiest_second.as_micros(),
            limits::TIME_PER_SECOND.as_micros(),
        )
    }
}

/// One hook's line: when it ended, which it was and how long it took.
fn ran(line: &Value) -> Option<(DateTime<Utc>, &str, Duration)> {
    if line.get("message")?.as_str()? != RAN {
        return None;
    }
    let at = DateTime::parse_from_rfc3339(line.get("timestamp")?.as_str()?)
        .ok()?
        .with_timezone(&Utc);
    let hook = line.get("hook")?.as_str()?;
    let took = Duration::from_micros(line.get("took_us")?.as_u64()?);
    Some((at, hook, took))
}

/// The times of the hooks in `lines`; `None` when none ran.
pub(crate) fn hook_times(lines: &[Value]) -> Option<HookTimes> {
    let hooks: Vec<(DateTime<Utc>, &str, Duration)> = lines.iter().filter_map(ran).collect();
    let mut times: Vec<Duration> = hooks.iter().map(|(_, _, took)| *took).collect();
    times.sort_unstable();
    let median = *times.get(times.len() / 2)?;
    let (slowest, slowest_hook) = hooks
        .iter()
        .map(|(_, hook, took)| (*took, *hook))
        .max_by_key(|(took, _)| *took)?;
    // The lines are in the order they were written, so their times never
    // go back: a window's start only moves forward.
    let mut busiest_second = Duration::ZERO;
    let mut within = Duration::ZERO;
    let mut start = 0;
    for (at, _, took) in &hooks {
        within += *took;
        while let Some((first, _, first_took)) = hooks.get(start) {
            if (*at - *first).num_milliseconds() < 1_000 {
                break;
            }
            within = within.saturating_sub(*first_took);
            start += 1;
        }
        busiest_second = busiest_second.max(within);
    }
    Some(HookTimes {
        ran: hooks.len(),
        median,
        slowest: (slowest, slowest_hook.to_owned()),
        busiest_second,
    })
}

/// Why each script in `lines` stopped, in order: the runner's own error
/// (`on_timer: the hook ran longer than one hook may`). Empty while every
/// script runs.
pub(crate) fn stops(lines: &[Value]) -> Vec<String> {
    lines
        .iter()
        .filter(|line| line.get("message").and_then(Value::as_str) == Some(WHY_STOPPED))
        .filter_map(|line| Some(line.get("error")?.as_str()?.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn hook(at: &str, hook: &str, took_us: u64) -> Value {
        json!({
            "timestamp": format!("2026-12-07T21:12:{at}Z"),
            "level": "DEBUG",
            "message": RAN,
            "hook": hook,
            "took_us": took_us,
            "operations": 1,
        })
    }

    #[test]
    fn the_times_are_read_from_the_runners_lines_alone() {
        let lines = [
            hook("18.609287", "on_timer", 1_951),
            json!({"timestamp": "2026-12-07T21:12:18.610756Z", "message": "the bot's mode sent chat", "took_us": 9_999}),
            hook("18.702189", "on_menu_open", 405),
            hook("19.076331", "on_timer", 5_085),
        ];

        let times = hook_times(&lines).unwrap();

        assert_eq!(
            times,
            HookTimes {
                ran: 3,
                median: Duration::from_micros(1_951),
                slowest: (Duration::from_micros(5_085), "on_timer".to_owned()),
                busiest_second: Duration::from_micros(1_951 + 405 + 5_085),
            }
        );
        assert_eq!(
            times.to_string(),
            "3 hooks ran: median 1951 µs, slowest 5085 µs (on_timer) of a hook's 5000; the most in one second 7441 µs of 20000"
        );
    }

    #[test]
    fn a_second_holds_the_hooks_that_ended_less_than_a_second_apart() {
        let lines = [
            hook("10.000000", "on_join", 1_000),
            hook("10.500000", "on_timer", 2_000),
            // A second after the first, to the microsecond: without it.
            hook("11.000000", "on_timer", 4_000),
            hook("11.499999", "on_click", 100),
            // Long after: a second of its own.
            hook("30.000000", "on_timer", 6_500),
        ];

        let times = hook_times(&lines).unwrap();

        // The last one alone beats 2,000 + 4,000 + 100, the most before it.
        assert_eq!(times.busiest_second, Duration::from_micros(6_500));
        let without_the_last = hook_times(&lines[..4]).unwrap();
        assert_eq!(
            without_the_last.busiest_second,
            Duration::from_micros(6_100)
        );
    }

    #[test]
    fn no_hook_is_no_times() {
        let lines = [json!({"timestamp": "2026-12-07T21:12:18Z", "message": "received"})];

        assert_eq!(hook_times(&lines), None);
        assert_eq!(hook_times(&[]), None);
    }

    #[test]
    fn a_stop_is_told_with_the_runners_own_error() {
        let lines = [
            hook("18.609287", "on_timer", 5_085),
            json!({
                "timestamp": "2026-12-07T21:12:19.077757Z",
                "level": "INFO",
                "message": "the bot's script stopped; the bot stays online and idle",
                "hook": "on_timer",
                "reason": "limit",
            }),
            json!({
                "timestamp": "2026-12-07T21:12:19.077822Z",
                "level": "DEBUG",
                "message": WHY_STOPPED,
                "error": "on_timer: the hook ran longer than one hook may",
            }),
        ];

        assert_eq!(
            stops(&lines),
            ["on_timer: the hook ran longer than one hook may"]
        );
        assert_eq!(stops(&lines[..1]), Vec::<String>::new());
    }
}
