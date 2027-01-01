//! What the log says of the packets azalea couldn't read (ADR-0062).
//!
//! azalea writes an `error` line for every one of them, and a healthy server
//! can send several a second to each bot. The agent's log holds every line of
//! azalea's back and only says how many there were (Plan.md P18.33), so what
//! was lost is said here: [`UnreadLog`] writes a count for each packet's name,
//! **at most once a minute for each bot**: the first at once, then what came
//! since. A line holds the bot, the name as azalea declares it and the count,
//! and nothing a server wrote.
//!
//! - **`info`,** not `warn`: no human can act on it, and on a server that
//!   draws a scoreboard in a form azalea doesn't read it comes every minute.
//!   What such a packet costs a bot is said where it costs something: a
//!   refused click has its reason, and so has a kick.
//! - **A bot's minute outlives its sessions,** so a bot that reconnects again
//!   and again doesn't write more. The counts are the connector's, one for
//!   each bot, forgotten an hour after the bot last lost a packet.
//! - The total is a counter of the connector's, which the agent exports.

use core::sync::atomic::{AtomicU64, Ordering};
use core::time::Duration;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use azalea::app::{App, Plugin, Update};
use azalea::ecs::system::{Local, Res};
use fleet_core::id::BotId;
use tracing::{Span, info};

use super::{Name, Unread, add};
use crate::events::BridgeControl;

/// The least time between two of a bot's reports.
const EVERY: Duration = Duration::from_mins(1);

/// How long a bot's counts are kept after it last lost a packet.
const KEPT: Duration = Duration::from_hours(1);

/// What a line calls a packet azalea couldn't tell.
pub(crate) const UNNAMED: &str = "unnamed";

/// Counts the packets the sessions of one connector couldn't read, for the
/// log and for the metrics.
#[derive(Debug, Default)]
pub(crate) struct UnreadLog {
    total: AtomicU64,
    bots: Mutex<HashMap<BotId, Tally>>,
}

/// What one bot lost since its last report.
#[derive(Debug)]
struct Tally {
    counts: Vec<(Name, u32)>,
    reported: Option<Instant>,
    /// When it last lost a packet.
    lost: Instant,
}

/// What is said of a bot's lost packets now.
#[derive(Debug, Default, PartialEq, Eq)]
struct Report {
    /// How many of each name, since the last report.
    counts: Vec<(Name, u32)>,
    /// Whether some are counted that the next report says.
    more: bool,
}

impl UnreadLog {
    /// How many packets every session together couldn't read. It only
    /// counts up.
    pub(crate) fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }

    /// Counts what `bot` lost up to `now`, and returns what is to be said.
    fn note<'a>(
        &self,
        bot: BotId,
        lost: impl Iterator<Item = (Option<&'a str>, u32)>,
        now: Instant,
    ) -> Report {
        let mut bots = self.bots.lock().unwrap_or_else(PoisonError::into_inner);
        let mut lost = lost.peekable();
        if lost.peek().is_some() {
            bots.retain(|_, tally| now.saturating_duration_since(tally.lost) <= KEPT);
            let tally = bots.entry(bot).or_insert_with(|| Tally {
                counts: Vec::new(),
                reported: None,
                lost: now,
            });
            tally.lost = now;
            for (name, count) in lost {
                self.total.fetch_add(u64::from(count), Ordering::Relaxed);
                add(&mut tally.counts, name, count);
            }
        }
        bots.get_mut(&bot)
            .map_or_else(Report::default, |tally| tally.report(now))
    }
}

impl Tally {
    /// What is to be said at `now`: everything counted, once the bot's last
    /// report is long enough ago.
    fn report(&mut self, now: Instant) -> Report {
        let waits =
            (self.reported).is_some_and(|reported| now.saturating_duration_since(reported) < EVERY);
        if waits || self.counts.is_empty() {
            return Report {
                counts: Vec::new(),
                more: !self.counts.is_empty(),
            };
        }
        self.reported = Some(now);
        Report {
            counts: core::mem::take(&mut self.counts),
            more: false,
        }
    }
}

/// Logs what the session's bot lost. One App runs one session, so its system
/// holds that session's bridge control, for its bot and its connector's
/// counters.
pub(crate) struct UnreadLogPlugin {
    pub(crate) control: BridgeControl,
    /// The session's span: azalea's runner is a task of its own, so nothing
    /// that runs in the App is in it by itself.
    pub(crate) span: Span,
}

impl Plugin for UnreadLogPlugin {
    fn build(&self, app: &mut App) {
        let control = self.control.clone();
        let span = self.span.clone();
        // `Unread` is this frame's own from `PreUpdate` on. The bot's last
        // session may have left something to say, so the first frame looks.
        app.init_resource::<Unread>().add_systems(
            Update,
            move |unread: Res<Unread>, mut nothing_left: Local<bool>| {
                if *nothing_left && unread.counts().next().is_none() {
                    return;
                }
                let bot_id = control.bot_id();
                let report = (control.unread_log()).note(bot_id, unread.counts(), Instant::now());
                *nothing_left = !report.more;
                for (name, count) in report.counts {
                    info!(
                        parent: &span,
                        %bot_id,
                        packet = name.as_deref().unwrap_or(UNNAMED),
                        count,
                        "azalea couldn't read packets the server sent"
                    );
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroUsize;
    use std::sync::Arc;

    use fleet_testkit::log_capture;
    use tracing::span::{Attributes, Id, Record};
    use tracing::{Event, Level, Metadata, Subscriber};

    use super::super::tests::{Reader, team, unread};
    use super::*;
    use crate::events::{EventCounters, EventSink, LivenessStamps, McEvents, bridge};

    const BOT: &str = "018bcfe5-6800-7bab-abab-abababababab";
    const TARGET: &str = "fleet_mc::unread::log";
    const OTHER: &str = "018bcfe5-6800-7cdc-8dcd-cdcdcdcdcdcd";

    fn bot(id: &str) -> BotId {
        id.parse().unwrap()
    }

    /// The bridge of a session of [`BOT`]'s, on a connector with `counters`.
    fn session(counters: &Arc<EventCounters>) -> (EventSink, McEvents) {
        bridge(
            bot(BOT),
            NonZeroUsize::MIN,
            Arc::clone(counters),
            Arc::new(LivenessStamps::new(Instant::now())),
        )
    }

    /// What `log` says when `id`'s bot lost `lost` at `now`.
    fn said(
        log: &UnreadLog,
        id: &str,
        lost: &[(Option<&str>, u32)],
        now: Instant,
    ) -> Vec<(Name, u32)> {
        log.note(bot(id), lost.iter().copied(), now).counts
    }

    fn named(name: &str, count: u32) -> (Name, u32) {
        (Some(name.into()), count)
    }

    const TEAMS: &[(Option<&str>, u32)] = &[(Some("set_player_team"), 5)];

    const SECOND: Duration = Duration::from_secs(1);

    /// The user's limit: a count, at most once a minute.
    #[test]
    fn a_bots_lost_packets_are_said_at_once_and_then_once_a_minute() {
        let log = UnreadLog::default();
        let start = Instant::now();

        let reports: Vec<(u32, Vec<(Name, u32)>)> = (0..=180)
            .map(|second| (second, said(&log, BOT, TEAMS, start + SECOND * second)))
            .filter(|(_, said)| !said.is_empty())
            .collect();

        assert_eq!(
            reports,
            [
                (0, vec![named("set_player_team", 5)]),
                (60, vec![named("set_player_team", 300)]),
                (120, vec![named("set_player_team", 300)]),
                (180, vec![named("set_player_team", 300)]),
            ]
        );
    }

    #[test]
    fn each_packet_has_its_own_count_and_one_without_a_name_too() {
        let log = UnreadLog::default();
        let lost = [(Some("open_screen"), 1), (None, 2), (Some("tab_list"), 3)];

        let said = said(&log, BOT, &lost, Instant::now());

        assert_eq!(
            said,
            [named("open_screen", 1), (None, 2), named("tab_list", 3)]
        );
    }

    /// What came right after a report is said when the minute is over,
    /// without another lost packet.
    #[test]
    fn what_is_left_is_said_after_the_minute_and_only_once() {
        let log = UnreadLog::default();
        let start = Instant::now();
        let note = |lost: &[(Option<&str>, u32)], after: Duration| {
            log.note(bot(BOT), lost.iter().copied(), start + after)
        };
        let _ = note(TEAMS, Duration::ZERO);

        let within = note(TEAMS, SECOND);
        let due = note(&[], EVERY);
        let later = note(&[], EVERY * 3);

        assert_eq!((within.counts, within.more), (vec![], true));
        assert_eq!(due.counts, [named("set_player_team", 5)]);
        assert!(!due.more);
        assert_eq!(later, Report::default());
    }

    #[test]
    fn each_bot_has_its_own_minute() {
        let log = UnreadLog::default();
        let now = Instant::now();
        let _ = said(&log, BOT, TEAMS, now);

        assert_eq!(said(&log, OTHER, TEAMS, now), [named("set_player_team", 5)]);
        assert_eq!(said(&log, BOT, TEAMS, now), []);
    }

    #[test]
    fn the_total_counts_every_packet_of_every_bot() {
        let log = UnreadLog::default();
        let now = Instant::now();

        let _ = said(&log, BOT, TEAMS, now);
        let _ = said(&log, BOT, &[(None, 1)], now);
        let _ = said(&log, OTHER, TEAMS, now);

        assert_eq!(log.total(), 11);
    }

    /// An agent that runs for months sees bots come and go.
    #[test]
    fn a_bot_that_loses_nothing_for_an_hour_is_forgotten() {
        let log = UnreadLog::default();
        let start = Instant::now();
        let _ = said(&log, BOT, TEAMS, start);

        let _ = said(&log, OTHER, TEAMS, start + KEPT);
        let kept = log.bots.lock().unwrap().len();
        let _ = said(&log, OTHER, TEAMS, start + KEPT + SECOND);

        assert_eq!(kept, 2);
        let bots = log.bots.lock().unwrap();
        assert_eq!(bots.keys().collect::<Vec<_>>(), [&bot(OTHER)]);
    }

    /// The whole way, with azalea's own reader: many lost packets, one line
    /// at `info`, and nothing of what they held. The next session of the
    /// same bot is still in the first one's minute.
    #[test]
    fn a_flood_over_two_sessions_is_one_line_without_content() {
        log_capture::install().unwrap();
        let counters = Arc::new(EventCounters::default());
        for _ in ["first", "second"] {
            let (sink, _events) = session(&counters);
            let mut reader = Reader::new();
            reader.app.add_plugins(UnreadLogPlugin {
                control: sink.control(),
                span: Span::none(),
            });
            for _ in 0..100 {
                reader.frame([unread(&team()), unread(&team())]);
            }
        }

        assert_eq!(counters.unread().total(), 400);
        assert_eq!(log_capture::count(TARGET, ""), 1);
        for part in [BOT, "packet=set_player_team ", "count=2 "] {
            assert_eq!(
                log_capture::count_at(TARGET, Level::INFO, part),
                1,
                "{part}"
            );
        }
        for part in ["sprite", "stone", "hud"] {
            assert_eq!(log_capture::count(TARGET, part), 0, "{part}");
        }
    }

    /// Notes the span each event is in, and gives every span the same ID.
    #[derive(Debug, Default, Clone)]
    struct Spans(Arc<Mutex<Vec<Option<Id>>>>);

    impl Spans {
        const ID: u64 = 7;
    }

    impl Subscriber for Spans {
        fn enabled(&self, metadata: &Metadata<'_>) -> bool {
            metadata.target().starts_with(TARGET)
        }
        fn new_span(&self, _: &Attributes<'_>) -> Id {
            Id::from_u64(Self::ID)
        }
        fn record(&self, _: &Id, _: &Record<'_>) {}
        fn record_follows_from(&self, _: &Id, _: &Id) {}
        fn event(&self, event: &Event<'_>) {
            self.0.lock().unwrap().push(event.parent().cloned());
        }
        fn enter(&self, _: &Id) {}
        fn exit(&self, _: &Id) {}
    }

    #[test]
    fn the_line_is_in_the_sessions_span() {
        let spans = Spans::default();
        // The process's own: Bevy may run the system on another thread.
        tracing::subscriber::set_global_default(spans.clone()).unwrap();
        let (sink, _events) = session(&Arc::default());
        let mut reader = Reader::new();
        reader.app.add_plugins(UnreadLogPlugin {
            control: sink.control(),
            span: tracing::info_span!("a_session"),
        });

        reader.frame([unread(&team())]);

        assert_eq!(*spans.0.lock().unwrap(), [Some(Id::from_u64(Spans::ID))]);
    }
}
