//! The watchdog's check: has a session stalled? (Plan.md P4.6, P18.49;
//! ADR-0008 §5, ADR-0010.)

use core::time::Duration;
use std::time::Instant;

use fleet_core::mc::Liveness;

use crate::config::RuntimeConfig;

/// The most one look adds to any of a session's times ([`Watch`]).
///
/// Looks come once a second, so on a machine that runs each one counts in
/// full, also when the bot was busy for a few seconds in between. It's a sixth
/// of the default timeouts: after a standstill a session has most of its time
/// left, and one that hung is found by the seventh look though they all come
/// late.
const MOST_A_LOOK_ADDS: Duration = Duration::from_secs(5);

/// How a session stalled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stall {
    /// No tick for the watchdog timeout: the session hung. Also one that
    /// hadn't joined that long after its connect timeout.
    Tick,
    /// No packet for the liveness timeout: the server froze or the link
    /// died. Ticks are client-side and keep going then.
    Packet,
    /// In no world for the watchdog timeout, though the session ticks on: a
    /// server took the bot out of its world and gave it no other.
    World,
}

/// What the watchdog has seen of one session, look by look, from the moment
/// the bot has it.
///
/// It adds four times up, each from what happened since its last look:
/// - **how long the session hasn't ticked.** At the watchdog's timeout it hung
///   ([`Stall::Tick`]). This one goes before the others, because a hung host
///   thread stops every stamp (ADR-0010).
/// - **how long it ticked on without a packet,** and **how long outside any
///   world** ([`Stall::Packet`], [`Stall::World`]). Both begin with the join: a
///   session that logs in is in no world yet, however long it takes.
/// - **how long the bot has it,** which says when one that hasn't joined hung.
///
/// **Only the time a session ticked counts against its server.** The last
/// packet is mostly older than the last tick, so behind a session that hung it
/// would be stale first, and the hang would pass for a silent server. One that
/// stopped ticking proves nothing about the server: it ticks again, or it
/// reaches the watchdog's timeout, however the timeouts lie.
///
/// **One look adds at most [`MOST_A_LOOK_ADDS`] to each.** On a machine that
/// stood still the look comes late, and everything is as old as the
/// standstill, though no session did anything wrong. So a standstill costs a
/// session a few seconds, and it has the rest of its time to tick again. No
/// look is skipped: one also comes late when the bot itself was busy, and a
/// session that hung is found after a bounded number of them.
///
/// The looks' times are tokio's clock as a std `Instant`, so paused time
/// controls the watchdog (ADR-0013).
#[derive(Debug, Clone, Copy)]
pub(super) struct Watch {
    /// [`MOST_A_LOOK_ADDS`], or half of a timeout that is shorter than twice
    /// that.
    most: Duration,
    tick_timeout: Duration,
    packet_timeout: Duration,
    /// How long the bot waits for the session to join.
    join_timeout: Duration,
    looked_at: Instant,
    seen: Liveness,
    /// Without a tick.
    still: Duration,
    /// Ticking without a packet.
    silent: Duration,
    /// Ticking outside any world.
    worldless: Duration,
    /// In all.
    watched: Duration,
}

impl Watch {
    /// Begins to watch a session with these stamps at `now`.
    pub(super) fn new(now: Instant, liveness: Liveness, config: &RuntimeConfig) -> Self {
        let tick_timeout = config.watchdog_timeout;
        let packet_timeout = config.packet_liveness_timeout;
        Self {
            most: MOST_A_LOOK_ADDS.min(tick_timeout.min(packet_timeout) / 2),
            tick_timeout,
            packet_timeout,
            // The session's own timeout runs on its own thread and from before
            // now, so it ends long before this one unless its thread hangs.
            join_timeout: config.connect_timeout.saturating_add(tick_timeout),
            looked_at: now,
            seen: liveness,
            still: Duration::ZERO,
            silent: Duration::ZERO,
            worldless: Duration::ZERO,
            watched: Duration::ZERO,
        }
    }

    /// Adds up what happened since the last look.
    fn look(&mut self, now: Instant, liveness: Liveness) {
        let Self {
            most,
            looked_at,
            seen,
            ..
        } = *self;
        let span = |from: Instant, to: Instant| to.saturating_duration_since(from).min(most);
        // The time since a stamp begins anew where the stamp moved. Otherwise
        // the span since the last look comes to it.
        let since = |so_far: Duration, before: Instant, stamp: Instant| {
            if stamp > before {
                Duration::ZERO
            } else {
                so_far
            }
        };
        let tick = liveness.last_tick;
        // How long the session ticked on, since the last look or since the
        // stamp if that is later.
        let ticked_on = |stamp: Instant| span(stamp.max(seen.last_tick), tick);

        let (world, packet) = (liveness.last_in_world, liveness.last_packet);
        self.still =
            since(self.still, seen.last_tick, tick).saturating_add(span(tick.max(looked_at), now));
        self.silent =
            since(self.silent, seen.last_packet, packet).saturating_add(ticked_on(packet));
        self.worldless =
            since(self.worldless, seen.last_in_world, world).saturating_add(ticked_on(world));
        self.watched = self.watched.saturating_add(span(looked_at, now));
        self.looked_at = now;
        self.seen = liveness;
    }

    /// Looks at the stamps of a session the bot is online with, at `now`: has
    /// it stalled?
    #[must_use]
    pub(super) fn online(&mut self, now: Instant, liveness: Liveness) -> Option<Stall> {
        self.look(now, liveness);
        if self.still >= self.tick_timeout {
            Some(Stall::Tick)
        } else if self.silent >= self.packet_timeout {
            Some(Stall::Packet)
        } else if self.worldless >= self.tick_timeout {
            Some(Stall::World)
        } else {
            None
        }
    }

    /// Looks at the stamps of a session that hasn't joined yet: it hung once
    /// the bot's own deadline is over, since one that didn't would have ended
    /// itself. How long it hasn't ticked is counted already, so one that hung
    /// before the join gets no more time after it.
    #[must_use]
    pub(super) fn connecting(&mut self, now: Instant, liveness: Liveness) -> Option<Stall> {
        self.look(now, liveness);
        self.silent = Duration::ZERO;
        self.worldless = Duration::ZERO;
        (self.watched >= self.join_timeout).then_some(Stall::Tick)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    /// Never, for a scene of some minutes.
    const NEVER: u64 = u64::MAX;

    /// A session that stops ticking, being in a world and hearing from its
    /// server at the given milliseconds.
    #[derive(Debug, Clone, Copy)]
    struct Scene {
        ticks: u64,
        world: u64,
        packets: u64,
    }

    impl Scene {
        fn stamps(self, start: Instant, now: u64) -> Liveness {
            let at = |stops: u64| start + Duration::from_millis(now.min(stops));
            Liveness {
                last_tick: at(self.ticks),
                last_in_world: at(self.world.min(self.ticks)),
                last_packet: at(self.packets),
            }
        }

        /// The first of the `looks` that finds a stall, once the bot joined
        /// at second `joins`.
        fn found(
            self,
            timeouts: [u64; 2],
            joins: u64,
            looks: impl IntoIterator<Item = u64>,
        ) -> Option<(u64, Stall)> {
            let [tick, packet] = timeouts.map(Duration::from_secs);
            let config = RuntimeConfig {
                watchdog_timeout: tick,
                packet_liveness_timeout: packet,
                ..RuntimeConfig::default()
            };
            let start = tokio::time::Instant::now().into_std();
            let mut watch = Watch::new(start, self.stamps(start, 0), &config);
            looks.into_iter().find_map(|second| {
                let liveness = self.stamps(start, second * 1_000);
                let now = start + Duration::from_secs(second);
                let found = if second > joins {
                    watch.online(now, liveness)
                } else {
                    watch.connecting(now, liveness)
                };
                found.map(|stall| (second, stall))
            })
        }
    }

    const HEALTHY: Scene = Scene {
        ticks: NEVER,
        world: NEVER,
        packets: NEVER,
    };

    /// The looks of a machine that runs.
    fn every_second() -> impl Iterator<Item = u64> {
        1..=300
    }

    /// The looks of one that stands still from second 10 on, for `duration`.
    fn standstill(duration: u64) -> impl Iterator<Item = u64> {
        (1..=10).chain((0..300).map(move |second| 10 + duration + second))
    }

    #[rstest]
    #[case::healthy(HEALTHY, None)]
    #[case::hung(Scene { ticks: 0, ..HEALTHY }, Some((30, Stall::Tick)))]
    #[case::hung_between_two_looks(Scene { ticks: 500, ..HEALTHY }, Some((31, Stall::Tick)))]
    #[case::silent(Scene { packets: 0, ..HEALTHY }, Some((30, Stall::Packet)))]
    #[case::in_no_world(Scene { world: 0, ..HEALTHY }, Some((30, Stall::World)))]
    #[case::silent_in_no_world(
        Scene { world: 0, packets: 0, ..HEALTHY },
        Some((30, Stall::Packet))
    )]
    // Behind a quiet server: it never ticked for the whole timeout without a
    // packet.
    #[case::hung_right_after_a_packet(
        Scene { packets: 0, ticks: 500, ..HEALTHY },
        Some((31, Stall::Tick))
    )]
    #[case::hung_long_after_a_packet(
        Scene { packets: 0, ticks: 29_000, ..HEALTHY },
        Some((59, Stall::Tick))
    )]
    #[case::silent_before_it_hung(
        Scene { packets: 0, ticks: 30_000, ..HEALTHY },
        Some((30, Stall::Packet))
    )]
    #[case::hung_in_no_world(
        Scene { world: 0, ticks: 2_000, ..HEALTHY },
        Some((32, Stall::Tick))
    )]
    fn a_stall_is_found_at_its_timeout(
        #[case] scene: Scene,
        #[case] expected: Option<(u64, Stall)>,
    ) {
        assert_eq!(scene.found([30, 30], 0, every_second()), expected);
    }

    #[rstest]
    #[case::silent([30, 10], Scene { packets: 0, ..HEALTHY }, (10, Stall::Packet))]
    #[case::silent_and_the_other_is_shorter([10, 30], Scene { packets: 0, ..HEALTHY }, (30, Stall::Packet))]
    #[case::hung([10, 30], Scene { ticks: 0, packets: 0, ..HEALTHY }, (10, Stall::Tick))]
    #[case::hung_and_the_other_is_shorter([30, 10], Scene { ticks: 0, packets: 0, ..HEALTHY }, (30, Stall::Tick))]
    #[case::hung_behind_a_quiet_server([30, 10], Scene { ticks: 9_000, packets: 0, ..HEALTHY }, (39, Stall::Tick))]
    #[case::in_no_world([30, 10], Scene { world: 0, ..HEALTHY }, (30, Stall::World))]
    fn each_stall_has_its_own_timeout(
        #[case] timeouts: [u64; 2],
        #[case] scene: Scene,
        #[case] expected: (u64, Stall),
    ) {
        assert_eq!(scene.found(timeouts, 0, every_second()), Some(expected));
    }

    /// It costs a stall 5 s of its 30, however long it takes, and half of a
    /// timeout that is shorter than 10 s.
    #[rstest]
    #[case::healthy(30, HEALTHY, None)]
    #[case::hung(30, Scene { ticks: 10_000, ..HEALTHY }, Some((25, Stall::Tick)))]
    #[case::silent(30, Scene { packets: 10_000, ..HEALTHY }, Some((25, Stall::Packet)))]
    #[case::in_no_world(30, Scene { world: 10_000, ..HEALTHY }, Some((25, Stall::World)))]
    #[case::hung_with_a_short_timeout(5, Scene { ticks: 10_000, ..HEALTHY }, Some((3, Stall::Tick)))]
    #[case::healthy_with_a_short_timeout(5, HEALTHY, None)]
    fn a_standstill_costs_a_few_seconds(
        #[values(45, 5 * 3_600)] duration: u64,
        #[case] timeout: u64,
        #[case] scene: Scene,
        #[case] seconds_later: Option<(u64, Stall)>,
    ) {
        let found = scene.found([timeout; 2], 0, standstill(duration));

        let expected = seconds_later.map(|(later, stall)| (10 + duration + later, stall));
        assert_eq!(found, expected);
    }

    /// No look is skipped, so nothing that stalled is kept without end.
    #[rstest]
    #[case::hung(Scene { ticks: 0, ..HEALTHY }, Stall::Tick)]
    #[case::silent(Scene { packets: 0, ..HEALTHY }, Stall::Packet)]
    #[case::in_no_world(Scene { world: 0, ..HEALTHY }, Stall::World)]
    fn a_stall_is_found_at_the_sixth_look_if_they_all_come_late(
        #[values(5, 6, 45, 5 * 3_600)] late: u64,
        #[case] scene: Scene,
        #[case] expected: Stall,
    ) {
        let looks = (1..=300).map(|look| look * late);

        let found = scene.found([30, 30], 0, looks);

        assert_eq!(found, Some((6 * late, expected)));
    }

    /// It ticked for most of the first late look's time, so that look has
    /// little to add.
    #[test]
    fn one_that_stalls_right_before_a_late_look_is_found_at_the_seventh() {
        let scene = Scene {
            ticks: 44_000,
            ..HEALTHY
        };
        let looks = (1..=300).map(|look| look * 45);

        let found = scene.found([30, 30], 0, looks);

        assert_eq!(found, Some((7 * 45, Stall::Tick)));
    }

    /// The bot's own deadline is 30 s after the connect timeout of 30 s.
    #[rstest]
    #[case::running(every_second().collect(), 60)]
    #[case::after_a_standstill(standstill(45).collect(), 100)]
    #[case::every_look_late((1..=300).map(|look| look * 45).collect(), 12 * 45)]
    fn a_session_that_doesnt_join_hung_whatever_its_stamps_say(
        #[case] looks: Vec<u64>,
        #[case] expected: u64,
        #[values(HEALTHY, Scene { ticks: 0, world: 0, packets: 0 })] scene: Scene,
    ) {
        let found = scene.found([30, 30], NEVER, looks);

        assert_eq!(found, Some((expected, Stall::Tick)));
    }

    /// A session logs in for 40 s: it ticks, but it's in no world and hears
    /// nothing yet. Only what comes after the join counts against its server.
    /// How long it hasn't ticked counts from before.
    #[rstest]
    #[case::and_all_is_well(HEALTHY, None)]
    #[case::and_hangs_as_it_joins(
        Scene { ticks: 40_030, world: 0, packets: 0 },
        Some((71, Stall::Tick))
    )]
    #[case::and_hung_before(
        Scene { ticks: 20_000, world: 0, packets: 0 },
        Some((50, Stall::Tick))
    )]
    #[case::and_the_server_stays_silent(
        Scene { packets: 0, ..HEALTHY },
        Some((70, Stall::Packet))
    )]
    #[case::and_the_server_gives_it_no_world(
        Scene { world: 0, ..HEALTHY },
        Some((70, Stall::World))
    )]
    fn a_sessions_server_has_its_whole_time_from_the_join_on(
        #[case] scene: Scene,
        #[case] expected: Option<(u64, Stall)>,
    ) {
        assert_eq!(scene.found([30, 30], 40, every_second()), expected);
    }

    /// A stamp may be later than the look's own time: the two aren't read at
    /// the same moment.
    #[test]
    fn stamps_later_than_the_look_are_fresh() {
        let start = tokio::time::Instant::now().into_std();
        let later = start + Duration::from_secs(100);
        let mut watch = Watch::new(start, HEALTHY.stamps(start, 0), &RuntimeConfig::default());

        let found = [1, 2].map(|second| {
            let now = start + Duration::from_secs(second);
            watch.online(now, HEALTHY.stamps(start, 100_000))
        });

        assert_eq!(watch.seen.last_tick, later);
        assert_eq!(found, [None; 2]);
    }
}
