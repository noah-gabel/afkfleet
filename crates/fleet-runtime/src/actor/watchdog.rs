//! The watchdog's check: has an online session stalled? (Plan.md P4.6;
//! ADR-0008 §5, ADR-0010.)

use core::time::Duration;
use std::time::Instant;

use fleet_core::mc::Liveness;

/// How an online session stalled.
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

/// What `liveness` says at a look that was `due` then:
/// - **[`Stall::Tick`]** when the last tick was at least `tick_timeout` old.
///   It goes before the others, because a hung host thread stops every stamp
///   (ADR-0010).
/// - **[`Stall::Packet`]** when the session ticked on for `packet_timeout`
///   without a packet, and **[`Stall::World`]** when it did for
///   `tick_timeout` outside any world.
///
/// **Only the time a session ticked counts against its server.** The last
/// packet is mostly older than the last tick, so behind a session that hung it
/// would be stale first, and the hang would pass for a silent server. One that
/// stopped ticking proves nothing about the server: it ticks again, or its
/// tick reaches `tick_timeout`, however the timeouts lie (P18.49).
///
/// **The moment the look was due counts, never the one it comes at.** On a
/// machine that stood still the watchdog looks late, and the stamps are as old
/// as the standstill, though no session did anything wrong (P18.49). At the
/// moment the look was due they were fresh, so the session gets one more
/// period, in which one that isn't hung stamps again. A session that hung
/// before the look was due is found by it, however late it comes.
///
/// `due` is tokio's clock as a std `Instant`, never `Instant::now()` or
/// `elapsed()`, so paused time controls the watchdog (ADR-0013). A stamp
/// later than `due` counts as fresh.
#[must_use]
pub(super) fn stall(
    liveness: Liveness,
    due: Instant,
    tick_timeout: Duration,
    packet_timeout: Duration,
) -> Option<Stall> {
    let ticked_until = liveness.last_tick.min(due);
    let ticked_since = |stamp| ticked_until.saturating_duration_since(stamp);
    if due.saturating_duration_since(liveness.last_tick) >= tick_timeout {
        Some(Stall::Tick)
    } else if ticked_since(liveness.last_packet) >= packet_timeout {
        Some(Stall::Packet)
    } else if ticked_since(liveness.last_in_world) >= tick_timeout {
        Some(Stall::World)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    const TIMEOUT: Duration = Duration::from_secs(30);

    /// `age` before `due`.
    fn ago(due: Instant, age: Duration) -> Instant {
        due.checked_sub(age).unwrap()
    }

    /// Stamps a tick, a tick in a world and a packet so many seconds before
    /// `due`.
    fn stamps(due: Instant, tick_age: f64, world_age: f64, packet_age: f64) -> Liveness {
        let ago = |age| ago(due, Duration::from_secs_f64(age));
        Liveness {
            last_tick: ago(tick_age),
            last_in_world: ago(world_age),
            last_packet: ago(packet_age),
        }
    }

    /// When the look was due.
    fn due() -> Instant {
        tokio::time::Instant::now().into_std() + Duration::from_secs(3_600)
    }

    #[rstest]
    #[case::fresh(0.0, 0.0, 0.0, None)]
    #[case::tick_just_fresh(29.999, 29.999, 0.0, None)]
    #[case::tick_exactly_stale(30.0, 30.0, 0.0, Some(Stall::Tick))]
    #[case::packet_just_fresh(0.0, 0.0, 29.999, None)]
    #[case::packet_exactly_stale(0.0, 0.0, 30.0, Some(Stall::Packet))]
    #[case::both_stale(30.0, 30.0, 60.0, Some(Stall::Tick))]
    // A session that hung behind a quiet server: it never ticked for the
    // whole timeout without a packet.
    #[case::hung_right_after_a_packet(29.0, 29.0, 30.0, None)]
    #[case::hung_long_after_a_packet(1.0, 1.0, 30.0, None)]
    #[case::hung_long_after_a_packet_and_found(30.0, 30.0, 59.0, Some(Stall::Tick))]
    #[case::silent_before_it_hung(5.0, 5.0, 35.0, Some(Stall::Packet))]
    #[case::out_of_the_world_for_a_while(0.0, 29.999, 0.0, None)]
    #[case::out_of_the_world_for_too_long(0.0, 30.0, 0.0, Some(Stall::World))]
    #[case::silent_out_of_the_world(0.0, 30.0, 30.0, Some(Stall::Packet))]
    #[case::hung_out_of_the_world(28.0, 30.0, 0.0, None)]
    #[case::hung_out_of_the_world_and_found(30.0, 32.0, 0.0, Some(Stall::Tick))]
    fn what_the_stamps_say(
        #[case] tick_age: f64,
        #[case] world_age: f64,
        #[case] packet_age: f64,
        #[case] expected: Option<Stall>,
    ) {
        let due = due();

        let stamps = stamps(due, tick_age, world_age, packet_age);
        let found = stall(stamps, due, TIMEOUT, TIMEOUT);

        assert_eq!(found, expected);
    }

    #[test]
    fn each_stamp_has_its_own_timeout() {
        let due = due();
        let [short, long] = [Duration::from_secs(10), Duration::from_secs(30)];
        let silent = stamps(due, 0.0, 0.0, 20.0);
        let hung = stamps(due, 20.0, 20.0, 20.0);

        assert_eq!(stall(silent, due, long, short), Some(Stall::Packet));
        assert_eq!(stall(silent, due, short, long), None);
        assert_eq!(stall(hung, due, short, long), Some(Stall::Tick));
        assert_eq!(stall(hung, due, long, short), None);
    }

    /// The machine stood still, and the session ticked again before the
    /// watchdog looked: that look was due when everything was fresh.
    #[test]
    fn ticks_after_the_look_was_due_prove_nothing() {
        let due = due();
        let later = due + Duration::from_secs(60);
        let liveness = Liveness {
            last_tick: later,
            ..stamps(due, 0.0, 1.0, 1.0)
        };

        assert_eq!(stall(liveness, due, TIMEOUT, TIMEOUT), None);
    }

    #[test]
    fn stamps_later_than_the_look_was_due_are_fresh() {
        let due = due();
        let later = due + Duration::from_secs(5);
        let liveness = Liveness {
            last_tick: later,
            last_in_world: later,
            last_packet: later,
        };

        assert_eq!(stall(liveness, due, TIMEOUT, TIMEOUT), None);
    }
}
