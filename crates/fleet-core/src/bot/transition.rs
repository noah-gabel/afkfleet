//! [`transition`]: the bot's lifecycle rules.

use core::num::NonZeroU32;

use chrono::{DateTime, Utc};

use super::{
    BotEvent, BotNotification, BotRules, BotState, Effect, FailReason, Hangs, PauseReason,
    Restarts, UnreadKicks,
};
use crate::disconnect::{DisconnectClass, DisconnectReason};
use crate::resilience::RetryPolicy;

/// The result of [`transition`]: the next state, and what the actor must do to
/// get there.
#[must_use = "a transition only takes effect when the actor applies it"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    /// The state after the event.
    pub state: BotState,
    /// What the actor executes, in this order.
    pub effects: Vec<Effect>,
}

/// Applies `event` to `state` at `now`.
///
/// `rules.retry()` decides when a bot has been online long enough to count as
/// stable: its attempt counter then starts over, and the circuit breaker
/// records a success. `rules.classify()` decides what the end of a session
/// means for a bot of its edition. An event that doesn't fit the state changes
/// nothing.
pub fn transition(
    state: &BotState,
    event: BotEvent,
    now: DateTime<Utc>,
    rules: &BotRules,
) -> Transition {
    let state = *state;
    let policy = rules.retry();
    match event {
        BotEvent::Start => start(state),
        BotEvent::Stop => stop(state, now, policy),
        BotEvent::Reset => match state {
            BotState::Failed { .. } => begin_run(),
            _ => unchanged(state),
        },
        BotEvent::Resume => match state {
            BotState::Paused { .. } => begin_run(),
            _ => unchanged(state),
        },
        BotEvent::SessionReady => session_ready(state),
        BotEvent::SessionUnavailable { retryable } => session_unavailable(state, retryable),
        BotEvent::Joined => joined(state, now),
        BotEvent::ConnectFailed(failure) => session_ended(
            state,
            rules.classify(&DisconnectReason::ConnectFailed { failure }),
            now,
            policy,
        ),
        BotEvent::Disconnected(reason) => {
            session_ended(state, rules.classify(&reason), now, policy)
        }
        BotEvent::RetryDue => retry_due(state),
        BotEvent::WatchdogTimeout => session_ended(
            state,
            rules.classify(&DisconnectReason::WatchdogTimeout),
            now,
            policy,
        ),
        BotEvent::Died => died(state),
        BotEvent::SessionClosed => session_closed(state, now, rules),
        BotEvent::CrashLoop => fail(FailReason::CrashLoop, leave(state, now, policy)),
    }
}

/// `Start`: from `Stopped` a new run begins; during `Stopping` the bot starts
/// again once the teardown has finished. `Paused` and `Failed` ignore it.
fn start(state: BotState) -> Transition {
    match state {
        BotState::Stopped => begin_run(),
        BotState::Stopping { restart: false } => Transition {
            state: BotState::Stopping { restart: true },
            effects: vec![Effect::ResetBreaker],
        },
        _ => unchanged(state),
    }
}

/// `Stop`: a session is torn down through `Stopping`; without one the bot stops
/// at once. `Paused` and `Failed` ignore it: they're already offline, and only
/// `Resume` and `Reset` leave them.
fn stop(state: BotState, now: DateTime<Utc>, policy: &RetryPolicy) -> Transition {
    match state {
        BotState::AwaitingSession { .. } | BotState::Backoff { .. } => Transition {
            state: BotState::Stopped,
            effects: Vec::new(),
        },
        BotState::Connecting { .. } | BotState::Online { .. } => Transition {
            state: BotState::Stopping { restart: false },
            effects: leave(state, now, policy),
        },
        BotState::Stopping { .. } => Transition {
            state: BotState::Stopping { restart: false },
            effects: Vec::new(),
        },
        BotState::Stopped | BotState::Paused { .. } | BotState::Failed { .. } => unchanged(state),
    }
}

/// `SessionReady`: connect with the credentials.
fn session_ready(state: BotState) -> Transition {
    match state {
        BotState::AwaitingSession {
            attempt,
            fresh,
            unread_kicks,
            restarts,
            hangs,
        } => Transition {
            state: BotState::Connecting {
                attempt,
                auth_retried: fresh,
                unread_kicks,
                restarts,
                hangs,
            },
            effects: vec![Effect::Connect],
        },
        _ => unchanged(state),
    }
}

/// `SessionUnavailable`: back off, or fail if asking again won't help. A
/// fresh request stays fresh through the backoff: no session arrived since
/// the rejected one, so the next attempt asks fresh again (ADR-0020, S1).
fn session_unavailable(state: BotState, retryable: bool) -> Transition {
    match state {
        BotState::AwaitingSession {
            attempt,
            fresh,
            unread_kicks,
            restarts,
            hangs,
        } if retryable => back_off(attempt, fresh, unread_kicks, restarts, hangs, Vec::new()),
        BotState::AwaitingSession { .. } => fail(FailReason::SessionDenied, Vec::new()),
        _ => unchanged(state),
    }
}

/// `Joined`: the bot is online, and its mode starts.
fn joined(state: BotState, now: DateTime<Utc>) -> Transition {
    match state {
        BotState::Connecting {
            attempt,
            unread_kicks,
            restarts,
            hangs,
            ..
        } => Transition {
            state: BotState::Online {
                since: now,
                attempt,
                unread_kicks,
                restarts,
                hangs,
            },
            effects: vec![Effect::StartMode],
        },
        _ => unchanged(state),
    }
}

/// `Died`: respawn and stay online.
fn died(state: BotState) -> Transition {
    match state {
        BotState::Online { .. } => Transition {
            state,
            effects: vec![Effect::Respawn],
        },
        _ => unchanged(state),
    }
}

/// `RetryDue`: the next attempt asks for a session, fresh when its backoff
/// says so.
fn retry_due(state: BotState) -> Transition {
    match state {
        BotState::Backoff {
            attempt,
            fresh,
            unread_kicks,
            restarts,
            hangs,
        } => request_session(
            attempt.saturating_add(1),
            fresh,
            unread_kicks,
            restarts,
            hangs,
            Vec::new(),
        ),
        _ => unchanged(state),
    }
}

/// `SessionClosed`: while `Stopping`, the teardown has finished. While
/// `Connecting` or `Online`, the session ended without saying why, which counts
/// as a crash.
fn session_closed(state: BotState, now: DateTime<Utc>, rules: &BotRules) -> Transition {
    match state {
        BotState::Stopping { restart: true } => request_session(
            NonZeroU32::MIN,
            false,
            UnreadKicks::NONE,
            Restarts::NONE,
            Hangs::NONE,
            Vec::new(),
        ),
        BotState::Stopping { restart: false } => Transition {
            state: BotState::Stopped,
            effects: Vec::new(),
        },
        _ => session_ended(
            state,
            rules.classify(&DisconnectReason::SessionCrashed),
            now,
            rules.retry(),
        ),
    }
}

/// The current session ended for a reason of class `class`.
fn session_ended(
    state: BotState,
    class: DisconnectClass,
    now: DateTime<Utc>,
    policy: &RetryPolicy,
) -> Transition {
    match state {
        BotState::Connecting {
            attempt,
            auth_retried,
            unread_kicks,
            restarts,
            hangs,
        } => connecting_ended(
            attempt,
            auth_retried,
            unread_kicks,
            restarts,
            hangs,
            class,
            now,
        ),
        BotState::Online {
            since,
            attempt,
            unread_kicks,
            restarts,
            hangs,
        } => {
            let effects = leave(state, now, policy);
            match class {
                // The session was accepted when the bot joined, so a rejected
                // one counts as transient, and so does one that never got to
                // the server. A fresh-token retry without a backoff would let
                // a server drive reconnects.
                DisconnectClass::Transient
                | DisconnectClass::AuthInvalid
                | DisconnectClass::ServerNotAsked => {
                    if policy.is_stable(since, now) {
                        back_off(
                            NonZeroU32::MIN,
                            false,
                            UnreadKicks::NONE,
                            Restarts::NONE,
                            hangs,
                            effects,
                        )
                    } else {
                        failed_attempt(attempt, hangs, effects)
                    }
                }
                DisconnectClass::Hung => {
                    // A session that lasted the stable period was a success
                    // for the attempts and the breaker, but it hung.
                    if policy.is_stable(since, now) {
                        hung(NonZeroU32::MIN, Restarts::NONE, hangs, now, effects, &[])
                    } else {
                        let retrying = [Effect::RecordFailure];
                        hung(attempt, Restarts::NONE, hangs, now, effects, &retrying)
                    }
                }
                DisconnectClass::KickUnread => {
                    // A session that lasted the stable period was a success,
                    // so this is the first such kick in a row again.
                    if policy.is_stable(since, now) {
                        kicked_unread(NonZeroU32::MIN, UnreadKicks::NONE, hangs, effects, &[])
                    } else {
                        kicked_unread(
                            attempt,
                            unread_kicks,
                            hangs,
                            effects,
                            &[Effect::RecordFailure],
                        )
                    }
                }
                DisconnectClass::Restarting => {
                    // A session that lasted the stable period was a success,
                    // so the server shuts down anew.
                    if policy.is_stable(since, now) {
                        next_try(NonZeroU32::MIN, Restarts::NONE, hangs, effects, &[])
                    } else {
                        next_try(attempt, restarts, hangs, effects, &[Effect::RecordFailure])
                    }
                }
                DisconnectClass::Kicked => fail(FailReason::Kicked, effects),
                DisconnectClass::Permanent { kind } => {
                    fail(FailReason::Permanent { kind }, effects)
                }
                DisconnectClass::Conflict { kind } => {
                    pause(PauseReason::Conflict { kind }, effects)
                }
            }
        }
        _ => unchanged(state),
    }
}

/// Connecting ended for a reason of class `class`.
fn connecting_ended(
    attempt: NonZeroU32,
    auth_retried: bool,
    unread_kicks: UnreadKicks,
    restarts: Restarts,
    hangs: Hangs,
    class: DisconnectClass,
    now: DateTime<Utc>,
) -> Transition {
    let mut effects = vec![Effect::Disconnect];
    match class {
        // Whatever kept the bot out, a server that's still away most of all,
        // used up a try to get back to one that shut down.
        DisconnectClass::Transient if restarts != Restarts::NONE => {
            next_try(attempt, restarts, hangs, effects, &[Effect::RecordFailure])
        }
        DisconnectClass::Transient => failed_attempt(attempt, hangs, effects),
        // The server had no say in this one, so the try is still the bot's.
        DisconnectClass::ServerNotAsked => {
            effects.push(Effect::RecordFailure);
            back_off(attempt, false, UnreadKicks::NONE, restarts, hangs, effects)
        }
        DisconnectClass::Restarting => {
            next_try(attempt, restarts, hangs, effects, &[Effect::RecordFailure])
        }
        DisconnectClass::Hung => {
            let retrying = [Effect::RecordFailure];
            hung(attempt, restarts, hangs, now, effects, &retrying)
        }
        DisconnectClass::KickUnread => kicked_unread(
            attempt,
            unread_kicks,
            hangs,
            effects,
            &[Effect::RecordFailure],
        ),
        DisconnectClass::Kicked => fail(FailReason::Kicked, effects),
        DisconnectClass::Permanent { kind } => fail(FailReason::Permanent { kind }, effects),
        DisconnectClass::Conflict { kind } => pause(PauseReason::Conflict { kind }, effects),
        // The first rejected session is retried at once with a fresh one; the
        // second fails the bot (ADR-0010).
        DisconnectClass::AuthInvalid if auth_retried => fail(FailReason::Auth, effects),
        DisconnectClass::AuthInvalid => {
            request_session(attempt, true, UnreadKicks::NONE, restarts, hangs, effects)
        }
    }
}

/// The effects of leaving `state`: stop the mode, tear the session down, and
/// tell the circuit breaker about a session that lasted the stable period.
fn leave(state: BotState, now: DateTime<Utc>, policy: &RetryPolicy) -> Vec<Effect> {
    match state {
        BotState::Connecting { .. } => vec![Effect::Disconnect],
        BotState::Online { since, .. } if policy.is_stable(since, now) => {
            vec![Effect::StopMode, Effect::Disconnect, Effect::RecordSuccess]
        }
        BotState::Online { .. } => vec![Effect::StopMode, Effect::Disconnect],
        _ => Vec::new(),
    }
}

/// A deliberate start: a new run with a closed circuit breaker.
fn begin_run() -> Transition {
    request_session(
        NonZeroU32::MIN,
        false,
        UnreadKicks::NONE,
        Restarts::NONE,
        Hangs::NONE,
        vec![Effect::ResetBreaker],
    )
}

/// Asks for a session for `attempt`, after `effects`.
fn request_session(
    attempt: NonZeroU32,
    fresh: bool,
    unread_kicks: UnreadKicks,
    restarts: Restarts,
    hangs: Hangs,
    mut effects: Vec<Effect>,
) -> Transition {
    effects.push(Effect::RequestSession { fresh });
    Transition {
        state: BotState::AwaitingSession {
            attempt,
            fresh,
            unread_kicks,
            restarts,
            hangs,
        },
        effects,
    }
}

/// Attempt `attempt` failed after its session arrived: report it to the
/// circuit breaker and back off, after `effects`. The next request isn't
/// fresh.
fn failed_attempt(attempt: NonZeroU32, hangs: Hangs, mut effects: Vec<Effect>) -> Transition {
    effects.push(Effect::RecordFailure);
    back_off(
        attempt,
        false,
        UnreadKicks::NONE,
        Restarts::NONE,
        hangs,
        effects,
    )
}

/// The bot's session hung on attempt `attempt` at `now`, after the hangs
/// `so_far`: it backs off as after any lost connection, or fails at the last
/// one it takes ([`Hangs`]). On its way back to a server that shut down, on
/// the try `restarts`, that used it up. `effects` come first, and `retrying`
/// only if it goes on.
fn hung(
    attempt: NonZeroU32,
    restarts: Restarts,
    so_far: Hangs,
    now: DateTime<Utc>,
    mut effects: Vec<Effect>,
    retrying: &[Effect],
) -> Transition {
    let Some(hangs) = so_far.one_more(now) else {
        return fail(FailReason::ConnectionHung, effects);
    };
    if restarts != Restarts::NONE {
        return next_try(attempt, restarts, hangs, effects, retrying);
    }
    effects.extend_from_slice(retrying);
    back_off(
        attempt,
        false,
        UnreadKicks::NONE,
        Restarts::NONE,
        hangs,
        effects,
    )
}

/// A Bedrock bot's server is shutting down, or still wasn't back on the try
/// `so_far`, which was attempt `attempt` (ADR-0082): the bot waits long and
/// tries once more, or fails when that was its last try. `effects` come first,
/// and `retrying` only if it goes on.
fn next_try(
    attempt: NonZeroU32,
    so_far: Restarts,
    hangs: Hangs,
    mut effects: Vec<Effect>,
    retrying: &[Effect],
) -> Transition {
    let Some(restarts) = so_far.one_more() else {
        return fail(FailReason::Kicked, effects);
    };
    effects.extend_from_slice(retrying);
    back_off(attempt, false, UnreadKicks::NONE, restarts, hangs, effects)
}

/// The server kicked the bot on attempt `attempt`, after `so_far` such kicks
/// in a row, and the reason couldn't be read (ADR-0062): it waits long, or
/// fails at the last one it takes. `effects` come first, and `retrying` only
/// if it goes on.
fn kicked_unread(
    attempt: NonZeroU32,
    so_far: UnreadKicks,
    hangs: Hangs,
    mut effects: Vec<Effect>,
    retrying: &[Effect],
) -> Transition {
    let Some(unread_kicks) = so_far.one_more() else {
        return fail(FailReason::KickUnread, effects);
    };
    effects.extend_from_slice(retrying);
    back_off(attempt, false, unread_kicks, Restarts::NONE, hangs, effects)
}

/// Backs off after attempt `attempt`, after `effects`; the next request asks
/// for a fresh session if `fresh`. While the last session ended with a kick
/// that couldn't be read, every wait is [`UnreadKicks::WAIT`], and while the
/// bot tries to get back to a server that shut down, [`Restarts::WAIT`].
pub(super) fn back_off(
    attempt: NonZeroU32,
    fresh: bool,
    unread_kicks: UnreadKicks,
    restarts: Restarts,
    hangs: Hangs,
    mut effects: Vec<Effect>,
) -> Transition {
    effects.push(if restarts != Restarts::NONE {
        Effect::ScheduleRetryIn {
            wait: Restarts::WAIT,
        }
    } else if unread_kicks != UnreadKicks::NONE {
        Effect::ScheduleRetryIn {
            wait: UnreadKicks::WAIT,
        }
    } else {
        Effect::ScheduleRetry { attempt }
    });
    Transition {
        state: BotState::Backoff {
            attempt,
            fresh,
            unread_kicks,
            restarts,
            hangs,
        },
        effects,
    }
}

/// Fails the bot for `reason` and alerts a human, after `effects`.
fn fail(reason: FailReason, mut effects: Vec<Effect>) -> Transition {
    effects.push(Effect::Notify(BotNotification::Failed { reason }));
    Transition {
        state: BotState::Failed { reason },
        effects,
    }
}

/// Pauses the bot for `reason` and alerts a human, after `effects`.
fn pause(reason: PauseReason, mut effects: Vec<Effect>) -> Transition {
    effects.push(Effect::Notify(BotNotification::Paused { reason }));
    Transition {
        state: BotState::Paused { reason },
        effects,
    }
}

/// Nothing happens: the event doesn't fit `state`.
fn unchanged(state: BotState) -> Transition {
    Transition {
        state,
        effects: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroU32;
    use core::time::Duration;

    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;
    use crate::account::Edition;
    use crate::bot::hangs::{hangs_at, hangs_strategy};
    use crate::bot::{BotNotification, FailReason, PauseReason};
    use crate::disconnect::{
        AccountRestriction, ConflictKind, ConflictTexts, ConnectFailure, DisconnectClass,
        DisconnectReason, PermanentKind, SessionServerFailure, Transfer,
    };
    use crate::time;
    use Effect::{
        Connect, Disconnect, RecordFailure, RecordSuccess, ResetBreaker, Respawn, StartMode,
        StopMode,
    };

    /// `now` in the example tests.
    const NOW: i64 = 10_000;

    const CONNECT_FAILURES: [ConnectFailure; 7] = [
        ConnectFailure::Refused,
        ConnectFailure::TimedOut,
        ConnectFailure::Unresolvable,
        ConnectFailure::HostUnavailable,
        ConnectFailure::Other,
        ConnectFailure::Blocked,
        ConnectFailure::TranslatorUnavailable,
    ];

    const SESSION_SERVER_FAILURES: [SessionServerFailure; 4] = [
        SessionServerFailure::Unreachable,
        SessionServerFailure::RateLimited,
        SessionServerFailure::TimedOut,
        SessionServerFailure::Unexpected,
    ];

    const DUPLICATE_LOGIN: PauseReason = PauseReason::Conflict {
        kind: ConflictKind::DuplicateLogin,
    };

    const fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    fn at(secs: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(secs, 0).unwrap()
    }

    fn n(attempt: u32) -> NonZeroU32 {
        NonZeroU32::new(attempt).unwrap()
    }

    /// The defaults of Appendix A: 5 s base, 300 s maximum, stable after 300 s.
    fn policy() -> RetryPolicy {
        RetryPolicy::try_new(secs(5), secs(300), secs(300)).unwrap()
    }

    /// The default policy and no conflict texts.
    fn rules() -> BotRules {
        BotRules::new(Edition::Java, policy(), ConflictTexts::default())
    }

    /// The default policy and the given conflict texts.
    fn rules_with(conflict_texts: &[&str]) -> BotRules {
        BotRules::new(
            Edition::Java,
            policy(),
            ConflictTexts::try_new(conflict_texts).unwrap(),
        )
    }

    fn apply(state: BotState, event: BotEvent) -> Transition {
        transition(&state, event, at(NOW), &rules())
    }

    /// The same for a Bedrock bot (ADR-0082).
    fn bedrock_rules() -> BotRules {
        BotRules::new(Edition::Bedrock, policy(), ConflictTexts::default())
    }

    fn apply_bedrock(state: BotState, event: BotEvent) -> Transition {
        transition(&state, event, at(NOW), &bedrock_rules())
    }

    fn to(state: BotState, effects: &[Effect]) -> Transition {
        Transition {
            state,
            effects: effects.to_vec(),
        }
    }

    /// Applies `events` from `state`, one second apart, and returns the final
    /// state and every effect.
    fn run(
        mut state: BotState,
        events: impl IntoIterator<Item = BotEvent>,
    ) -> (BotState, Vec<Effect>) {
        let mut effects = Vec::new();
        for (second, event) in (0..).zip(events) {
            let next = transition(&state, event, at(NOW + second), &rules());
            effects.extend(next.effects);
            state = next.state;
        }
        (state, effects)
    }

    fn has_session(state: BotState) -> bool {
        matches!(state, BotState::Connecting { .. } | BotState::Online { .. })
    }

    // States.

    fn awaiting(attempt: u32, fresh: bool) -> BotState {
        BotState::AwaitingSession {
            attempt: n(attempt),
            fresh,
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        }
    }

    fn connecting(attempt: u32, auth_retried: bool) -> BotState {
        BotState::Connecting {
            attempt: n(attempt),
            auth_retried,
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        }
    }

    /// Online for 10 s at `NOW`: not stable yet.
    fn online(attempt: u32) -> BotState {
        BotState::Online {
            since: at(NOW - 10),
            attempt: n(attempt),
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        }
    }

    /// Online for exactly the stable period at `NOW`.
    fn stable_online(attempt: u32) -> BotState {
        BotState::Online {
            since: at(NOW - 300),
            attempt: n(attempt),
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        }
    }

    fn backoff(attempt: u32) -> BotState {
        BotState::Backoff {
            attempt: n(attempt),
            fresh: false,
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        }
    }

    /// A backoff whose next attempt asks for a fresh session (ADR-0020, S1).
    fn fresh_backoff(attempt: u32) -> BotState {
        BotState::Backoff {
            attempt: n(attempt),
            fresh: true,
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        }
    }

    fn paused() -> BotState {
        BotState::Paused {
            reason: DUPLICATE_LOGIN,
        }
    }

    fn failed(reason: FailReason) -> BotState {
        BotState::Failed { reason }
    }

    fn stopping(restart: bool) -> BotState {
        BotState::Stopping { restart }
    }

    fn permanent(kind: PermanentKind) -> FailReason {
        FailReason::Permanent { kind }
    }

    // Effects.

    fn request(fresh: bool) -> Effect {
        Effect::RequestSession { fresh }
    }

    fn retry(attempt: u32) -> Effect {
        Effect::ScheduleRetry {
            attempt: n(attempt),
        }
    }

    fn fail(reason: FailReason) -> Effect {
        Effect::Notify(BotNotification::Failed { reason })
    }

    /// The wait after a kick that couldn't be read.
    fn long_wait() -> Effect {
        Effect::ScheduleRetryIn {
            wait: UnreadKicks::WAIT,
        }
    }

    fn is_a_retry(effect: &Effect) -> bool {
        matches!(
            effect,
            Effect::ScheduleRetry { .. } | Effect::ScheduleRetryIn { .. }
        )
    }

    fn pause() -> Effect {
        Effect::Notify(BotNotification::Paused {
            reason: DUPLICATE_LOGIN,
        })
    }

    // Disconnect reasons.

    fn kick(key: &str) -> DisconnectReason {
        DisconnectReason::kicked(Some(key), "bye")
    }

    fn transient() -> DisconnectReason {
        DisconnectReason::ConnectionClosed
    }

    fn banned() -> DisconnectReason {
        kick("multiplayer.disconnect.banned")
    }

    fn not_whitelisted() -> DisconnectReason {
        kick("multiplayer.disconnect.not_whitelisted")
    }

    fn wrong_version() -> DisconnectReason {
        kick("multiplayer.disconnect.incompatible")
    }

    fn duplicate_login() -> DisconnectReason {
        kick("multiplayer.disconnect.duplicate_login")
    }

    fn unverified() -> DisconnectReason {
        kick("multiplayer.disconnect.unverified_username")
    }

    fn account_banned() -> DisconnectReason {
        DisconnectReason::AccountRestricted {
            restriction: AccountRestriction::Banned,
        }
    }

    fn multiplayer_disabled() -> DisconnectReason {
        DisconnectReason::AccountRestricted {
            restriction: AccountRestriction::MultiplayerDisabled,
        }
    }

    fn session_server_failed(failure: SessionServerFailure) -> DisconnectReason {
        DisconnectReason::SessionServerFailed { failure }
    }

    /// What a `BungeeCord` or Velocity proxy tells the newcomer when the
    /// same account logs in again: plain text, no translation key. The
    /// session that is on hears nothing of it (ADR-0066).
    fn plain_text_kick() -> DisconnectReason {
        DisconnectReason::kicked(None, "You are already connected to this proxy!")
    }

    /// One reason of every kind the classifier knows.
    fn reasons() -> Vec<DisconnectReason> {
        let mut reasons = vec![
            DisconnectReason::ConnectionClosed,
            DisconnectReason::AuthRejected,
            DisconnectReason::SessionCrashed,
            DisconnectReason::WatchdogTimeout,
            DisconnectReason::LivenessTimeout,
            DisconnectReason::RespawnFailed,
            DisconnectReason::KickUnread,
            DisconnectReason::Transferred(Transfer::new(None)),
            DisconnectReason::ServerBansTranslators,
            banned(),
            not_whitelisted(),
            wrong_version(),
            duplicate_login(),
            unverified(),
            plain_text_kick(),
            kick("multiplayer.disconnect.server_shutdown"),
            account_banned(),
            multiplayer_disabled(),
        ];
        reasons.extend(CONNECT_FAILURES.map(|failure| DisconnectReason::ConnectFailed { failure }));
        reasons.extend(SESSION_SERVER_FAILURES.map(session_server_failed));
        reasons
    }

    /// One event of every variant, and `Disconnected` once per class.
    fn all_events() -> Vec<BotEvent> {
        vec![
            BotEvent::Start,
            BotEvent::Stop,
            BotEvent::Reset,
            BotEvent::Resume,
            BotEvent::SessionReady,
            BotEvent::SessionUnavailable { retryable: true },
            BotEvent::SessionUnavailable { retryable: false },
            BotEvent::Joined,
            BotEvent::ConnectFailed(ConnectFailure::Refused),
            BotEvent::Disconnected(transient()),
            BotEvent::Disconnected(banned()),
            BotEvent::Disconnected(duplicate_login()),
            BotEvent::Disconnected(DisconnectReason::AuthRejected),
            BotEvent::Disconnected(DisconnectReason::KickUnread),
            BotEvent::RetryDue,
            BotEvent::WatchdogTimeout,
            BotEvent::Died,
            BotEvent::SessionClosed,
            BotEvent::CrashLoop,
        ]
    }

    /// Numbers the variants. It stops compiling when `BotEvent` gains one, so
    /// `all_events` can't fall behind.
    fn variant(event: &BotEvent) -> usize {
        match event {
            BotEvent::Start => 0,
            BotEvent::Stop => 1,
            BotEvent::Reset => 2,
            BotEvent::Resume => 3,
            BotEvent::SessionReady => 4,
            BotEvent::SessionUnavailable { .. } => 5,
            BotEvent::Joined => 6,
            BotEvent::ConnectFailed(_) => 7,
            BotEvent::Disconnected(_) => 8,
            BotEvent::RetryDue => 9,
            BotEvent::WatchdogTimeout => 10,
            BotEvent::Died => 11,
            BotEvent::SessionClosed => 12,
            BotEvent::CrashLoop => 13,
        }
    }

    #[test]
    fn all_events_cover_every_variant() {
        let mut covered: Vec<usize> = all_events().iter().map(variant).collect();
        covered.dedup();
        assert_eq!(covered, (0..=13).collect::<Vec<_>>());
    }

    #[rstest]
    #[case::start(
        BotState::Stopped,
        BotEvent::Start,
        to(awaiting(1, false), &[ResetBreaker, request(false)])
    )]
    #[case::reset_after_auth_failed(
        failed(FailReason::Auth),
        BotEvent::Reset,
        to(awaiting(1, false), &[ResetBreaker, request(false)])
    )]
    #[case::reset_after_a_ban(
        failed(permanent(PermanentKind::Banned)),
        BotEvent::Reset,
        to(awaiting(1, false), &[ResetBreaker, request(false)])
    )]
    #[case::resume(
        paused(),
        BotEvent::Resume,
        to(awaiting(1, false), &[ResetBreaker, request(false)])
    )]
    #[case::start_while_stopping(
        stopping(false),
        BotEvent::Start,
        to(stopping(true), &[ResetBreaker])
    )]
    #[case::stop_while_awaiting_a_session(
        awaiting(2, true),
        BotEvent::Stop,
        to(BotState::Stopped, &[])
    )]
    #[case::stop_during_backoff(backoff(3), BotEvent::Stop, to(BotState::Stopped, &[]))]
    #[case::stop_during_a_fresh_backoff(
        fresh_backoff(3),
        BotEvent::Stop,
        to(BotState::Stopped, &[])
    )]
    #[case::stop_while_connecting(
        connecting(2, false),
        BotEvent::Stop,
        to(stopping(false), &[Disconnect])
    )]
    #[case::stop_while_online(
        online(2),
        BotEvent::Stop,
        to(stopping(false), &[StopMode, Disconnect])
    )]
    #[case::stop_after_the_stable_period(
        stable_online(2),
        BotEvent::Stop,
        to(stopping(false), &[StopMode, Disconnect, RecordSuccess])
    )]
    #[case::stop_cancels_a_restart(stopping(true), BotEvent::Stop, to(stopping(false), &[]))]
    #[case::teardown_finished(
        stopping(false),
        BotEvent::SessionClosed,
        to(BotState::Stopped, &[])
    )]
    #[case::teardown_finished_before_a_restart(
        stopping(true),
        BotEvent::SessionClosed,
        to(awaiting(1, false), &[request(false)])
    )]
    fn starting_and_stopping(
        #[case] state: BotState,
        #[case] event: BotEvent,
        #[case] expected: Transition,
    ) {
        assert_eq!(apply(state, event), expected);
    }

    #[rstest]
    #[case::session_ready(
        awaiting(3, false),
        BotEvent::SessionReady,
        to(connecting(3, false), &[Connect])
    )]
    #[case::fresh_session_ready(
        awaiting(3, true),
        BotEvent::SessionReady,
        to(connecting(3, true), &[Connect])
    )]
    #[case::session_unavailable(
        awaiting(3, false),
        BotEvent::SessionUnavailable { retryable: true },
        to(backoff(3), &[retry(3)])
    )]
    // No session arrived after the rejected one, so the next request stays
    // fresh (ADR-0020, S1).
    #[case::fresh_session_unavailable(
        awaiting(3, true),
        BotEvent::SessionUnavailable { retryable: true },
        to(fresh_backoff(3), &[retry(3)])
    )]
    #[case::session_denied(
        awaiting(3, false),
        BotEvent::SessionUnavailable { retryable: false },
        to(failed(FailReason::SessionDenied), &[fail(FailReason::SessionDenied)])
    )]
    #[case::fresh_session_denied(
        awaiting(3, true),
        BotEvent::SessionUnavailable { retryable: false },
        to(failed(FailReason::SessionDenied), &[fail(FailReason::SessionDenied)])
    )]
    #[case::joined(
        connecting(3, true),
        BotEvent::Joined,
        to(BotState::Online { since: at(NOW), attempt: n(3), unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE }, &[StartMode])
    )]
    #[case::died(online(3), BotEvent::Died, to(online(3), &[Respawn]))]
    #[case::retry_due(backoff(3), BotEvent::RetryDue, to(awaiting(4, false), &[request(false)]))]
    #[case::fresh_retry_due(
        fresh_backoff(3),
        BotEvent::RetryDue,
        to(awaiting(4, true), &[request(true)])
    )]
    #[case::retry_due_saturates(
        backoff(u32::MAX),
        BotEvent::RetryDue,
        to(awaiting(u32::MAX, false), &[request(false)])
    )]
    fn sessions_and_retries(
        #[case] state: BotState,
        #[case] event: BotEvent,
        #[case] expected: Transition,
    ) {
        assert_eq!(apply(state, event), expected);
    }

    #[rstest]
    #[case::stopped(BotState::Stopped, &[fail(FailReason::CrashLoop)])]
    #[case::awaiting_session(awaiting(2, true), &[fail(FailReason::CrashLoop)])]
    #[case::connecting(connecting(2, false), &[Disconnect, fail(FailReason::CrashLoop)])]
    #[case::online(online(2), &[StopMode, Disconnect, fail(FailReason::CrashLoop)])]
    #[case::stable_online(
        stable_online(2),
        &[StopMode, Disconnect, RecordSuccess, fail(FailReason::CrashLoop)]
    )]
    #[case::backoff(backoff(2), &[fail(FailReason::CrashLoop)])]
    #[case::fresh_backoff(fresh_backoff(2), &[fail(FailReason::CrashLoop)])]
    #[case::paused(paused(), &[fail(FailReason::CrashLoop)])]
    #[case::failed_after_a_ban(
        failed(permanent(PermanentKind::Banned)),
        &[fail(FailReason::CrashLoop)]
    )]
    #[case::failed_by_a_crash_loop(failed(FailReason::CrashLoop), &[fail(FailReason::CrashLoop)])]
    #[case::stopping(stopping(false), &[fail(FailReason::CrashLoop)])]
    #[case::restarting(stopping(true), &[fail(FailReason::CrashLoop)])]
    fn crash_loop_fails_the_bot_from_any_state(
        #[case] state: BotState,
        #[case] effects: &[Effect],
    ) {
        assert_eq!(
            apply(state, BotEvent::CrashLoop),
            to(failed(FailReason::CrashLoop), effects)
        );
    }

    #[rstest]
    #[case::transient(
        connecting(2, false),
        BotEvent::Disconnected(transient()),
        to(backoff(2), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::transient_with_a_fresh_session(
        connecting(2, true),
        BotEvent::Disconnected(transient()),
        to(backoff(2), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::connect_failed(
        connecting(2, false),
        BotEvent::ConnectFailed(ConnectFailure::Refused),
        to(backoff(2), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::watchdog_timeout(
        connecting(2, false),
        BotEvent::WatchdogTimeout,
        to(backoff(2).hung(hangs_at(&[NOW])), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::session_closed(
        connecting(2, false),
        BotEvent::SessionClosed,
        to(backoff(2), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::banned(
        connecting(2, false),
        BotEvent::Disconnected(banned()),
        to(
            failed(permanent(PermanentKind::Banned)),
            &[Disconnect, fail(permanent(PermanentKind::Banned))]
        )
    )]
    #[case::not_whitelisted(
        connecting(2, false),
        BotEvent::Disconnected(not_whitelisted()),
        to(
            failed(permanent(PermanentKind::NotWhitelisted)),
            &[Disconnect, fail(permanent(PermanentKind::NotWhitelisted))]
        )
    )]
    #[case::wrong_version(
        connecting(2, false),
        BotEvent::Disconnected(wrong_version()),
        to(
            failed(permanent(PermanentKind::WrongVersion)),
            &[Disconnect, fail(permanent(PermanentKind::WrongVersion))]
        )
    )]
    #[case::account_banned(
        connecting(2, false),
        BotEvent::Disconnected(account_banned()),
        to(
            failed(permanent(PermanentKind::AccountBanned)),
            &[Disconnect, fail(permanent(PermanentKind::AccountBanned))]
        )
    )]
    #[case::multiplayer_disabled(
        connecting(2, false),
        BotEvent::Disconnected(multiplayer_disabled()),
        to(
            failed(permanent(PermanentKind::MultiplayerDisabled)),
            &[Disconnect, fail(permanent(PermanentKind::MultiplayerDisabled))]
        )
    )]
    // Unlike a rejected token, an outage gets a backoff, not a fresh session.
    #[case::session_server_failed(
        connecting(2, false),
        BotEvent::Disconnected(session_server_failed(SessionServerFailure::Unreachable)),
        to(backoff(2), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::session_server_failed_with_a_fresh_session(
        connecting(2, true),
        BotEvent::Disconnected(session_server_failed(SessionServerFailure::TimedOut)),
        to(backoff(2), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::duplicate_login(
        connecting(2, false),
        BotEvent::Disconnected(duplicate_login()),
        to(paused(), &[Disconnect, pause()])
    )]
    #[case::auth_rejected(
        connecting(2, false),
        BotEvent::Disconnected(DisconnectReason::AuthRejected),
        to(awaiting(2, true), &[Disconnect, request(true)])
    )]
    #[case::unverified_username(
        connecting(2, false),
        BotEvent::Disconnected(unverified()),
        to(awaiting(2, true), &[Disconnect, request(true)])
    )]
    #[case::auth_rejected_again(
        connecting(2, true),
        BotEvent::Disconnected(DisconnectReason::AuthRejected),
        to(failed(FailReason::Auth), &[Disconnect, fail(FailReason::Auth)])
    )]
    #[case::unverified_username_again(
        connecting(2, true),
        BotEvent::Disconnected(unverified()),
        to(failed(FailReason::Auth), &[Disconnect, fail(FailReason::Auth)])
    )]
    fn session_ends_while_connecting(
        #[case] state: BotState,
        #[case] event: BotEvent,
        #[case] expected: Transition,
    ) {
        assert_eq!(apply(state, event), expected);
    }

    #[rstest]
    #[case::transient(
        online(2),
        BotEvent::Disconnected(transient()),
        to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    #[case::transient_after_the_stable_period(
        stable_online(2),
        BotEvent::Disconnected(transient()),
        to(backoff(1), &[StopMode, Disconnect, RecordSuccess, retry(1)])
    )]
    #[case::liveness_timeout(
        online(2),
        BotEvent::Disconnected(DisconnectReason::LivenessTimeout),
        to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    #[case::respawn_failed(
        online(2),
        BotEvent::Disconnected(DisconnectReason::RespawnFailed),
        to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    #[case::watchdog_timeout(
        online(2),
        BotEvent::WatchdogTimeout,
        to(backoff(2).hung(hangs_at(&[NOW])), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    #[case::session_closed(
        online(2),
        BotEvent::SessionClosed,
        to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    #[case::connect_failed(
        online(2),
        BotEvent::ConnectFailed(ConnectFailure::TimedOut),
        to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    // A plain-text kick, such as a proxy's duplicate login, is transient here: only a server's
    // conflict texts (P4.1's `ConflictTexts::classify`) make it a conflict.
    #[case::plain_text_kick(
        online(2),
        BotEvent::Disconnected(plain_text_kick()),
        to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    // The session was accepted at join, so no fresh-token shortcut: a server
    // can't make the bot reconnect without a backoff.
    #[case::auth_rejected(
        online(2),
        BotEvent::Disconnected(DisconnectReason::AuthRejected),
        to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    #[case::auth_rejected_after_the_stable_period(
        stable_online(2),
        BotEvent::Disconnected(DisconnectReason::AuthRejected),
        to(backoff(1), &[StopMode, Disconnect, RecordSuccess, retry(1)])
    )]
    #[case::banned(
        online(2),
        BotEvent::Disconnected(banned()),
        to(
            failed(permanent(PermanentKind::Banned)),
            &[StopMode, Disconnect, fail(permanent(PermanentKind::Banned))]
        )
    )]
    #[case::banned_after_the_stable_period(
        stable_online(2),
        BotEvent::Disconnected(banned()),
        to(
            failed(permanent(PermanentKind::Banned)),
            &[StopMode, Disconnect, RecordSuccess, fail(permanent(PermanentKind::Banned))]
        )
    )]
    #[case::account_banned(
        online(2),
        BotEvent::Disconnected(account_banned()),
        to(
            failed(permanent(PermanentKind::AccountBanned)),
            &[StopMode, Disconnect, fail(permanent(PermanentKind::AccountBanned))]
        )
    )]
    #[case::multiplayer_disabled_after_the_stable_period(
        stable_online(2),
        BotEvent::Disconnected(multiplayer_disabled()),
        to(
            failed(permanent(PermanentKind::MultiplayerDisabled)),
            &[
                StopMode,
                Disconnect,
                RecordSuccess,
                fail(permanent(PermanentKind::MultiplayerDisabled)),
            ]
        )
    )]
    #[case::session_server_failed(
        online(2),
        BotEvent::Disconnected(session_server_failed(SessionServerFailure::RateLimited)),
        to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    #[case::session_server_failed_after_the_stable_period(
        stable_online(2),
        BotEvent::Disconnected(session_server_failed(SessionServerFailure::Unexpected)),
        to(backoff(1), &[StopMode, Disconnect, RecordSuccess, retry(1)])
    )]
    #[case::duplicate_login(
        online(2),
        BotEvent::Disconnected(duplicate_login()),
        to(paused(), &[StopMode, Disconnect, pause()])
    )]
    #[case::duplicate_login_after_the_stable_period(
        stable_online(2),
        BotEvent::Disconnected(duplicate_login()),
        to(paused(), &[StopMode, Disconnect, RecordSuccess, pause()])
    )]
    fn session_ends_while_online(
        #[case] state: BotState,
        #[case] event: BotEvent,
        #[case] expected: Transition,
    ) {
        assert_eq!(apply(state, event), expected);
    }

    /// A proxy's plain-text duplicate-login kick (a placeholder text).
    const PROXY_TEXT: &str = "You are already connected to this proxy!";

    #[rstest]
    #[case::connecting(connecting(2, false), to(paused(), &[Disconnect, pause()]))]
    #[case::online(online(2), to(paused(), &[StopMode, Disconnect, pause()]))]
    #[case::stable_online(
        stable_online(2),
        to(paused(), &[StopMode, Disconnect, RecordSuccess, pause()])
    )]
    fn a_listed_plain_text_kick_pauses_the_bot(
        #[case] state: BotState,
        #[case] expected: Transition,
    ) {
        let event = BotEvent::Disconnected(DisconnectReason::kicked(None, PROXY_TEXT));

        assert_eq!(
            transition(&state, event, at(NOW), &rules_with(&[PROXY_TEXT])),
            expected
        );
    }

    #[test]
    fn an_unlisted_plain_text_kick_stays_transient() {
        let event = BotEvent::Disconnected(DisconnectReason::kicked(None, "Server restarting"));

        assert_eq!(
            transition(&online(2), event, at(NOW), &rules_with(&[PROXY_TEXT])),
            to(backoff(2), &[StopMode, Disconnect, RecordFailure, retry(2)])
        );
    }

    #[test]
    fn a_permanent_key_wins_over_a_listed_text() {
        let event = BotEvent::Disconnected(DisconnectReason::kicked(
            Some("multiplayer.disconnect.banned"),
            PROXY_TEXT,
        ));

        let banned = permanent(PermanentKind::Banned);
        assert_eq!(
            transition(&online(2), event, at(NOW), &rules_with(&[PROXY_TEXT])),
            to(failed(banned), &[StopMode, Disconnect, fail(banned)])
        );
    }

    #[rstest]
    fn session_end_events_match_their_disconnect_reasons(
        #[values(connecting(2, false), connecting(2, true), online(2), stable_online(2))]
        state: BotState,
    ) {
        assert_eq!(
            apply(state, BotEvent::WatchdogTimeout),
            apply(
                state,
                BotEvent::Disconnected(DisconnectReason::WatchdogTimeout)
            )
        );
        assert_eq!(
            apply(state, BotEvent::SessionClosed),
            apply(
                state,
                BotEvent::Disconnected(DisconnectReason::SessionCrashed)
            )
        );
        for failure in CONNECT_FAILURES {
            assert_eq!(
                apply(state, BotEvent::ConnectFailed(failure)),
                apply(
                    state,
                    BotEvent::Disconnected(DisconnectReason::ConnectFailed { failure })
                )
            );
        }
    }

    #[rstest]
    #[case::not_yet(299, to(backoff(4), &[StopMode, Disconnect, RecordFailure, retry(4)]))]
    #[case::exactly_at_the_period(
        300,
        to(backoff(1), &[StopMode, Disconnect, RecordSuccess, retry(1)])
    )]
    #[case::clock_went_backwards(
        -10,
        to(backoff(4), &[StopMode, Disconnect, RecordFailure, retry(4)])
    )]
    fn attempt_counter_starts_over_after_the_stable_period(
        #[case] online_for: i64,
        #[case] expected: Transition,
    ) {
        let state = BotState::Online {
            since: at(1_000),
            attempt: n(4),
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        };
        let event = BotEvent::Disconnected(transient());

        assert_eq!(
            transition(&state, event, at(1_000 + online_for), &rules()),
            expected
        );
    }

    #[test]
    fn the_first_retry_waits_the_base_delay() {
        let (state, effects) = run(
            BotState::Stopped,
            [
                BotEvent::Start,
                BotEvent::SessionReady,
                BotEvent::ConnectFailed(ConnectFailure::Refused),
            ],
        );

        assert_eq!(state, backoff(1));
        assert_eq!(effects.last(), Some(&retry(1)));
        assert_eq!(policy().bounds(n(1)), (secs(5), secs(10)));
    }

    #[test]
    fn an_offline_account_on_an_online_mode_server_fails_after_one_fresh_session() {
        let (state, effects) = run(
            BotState::Stopped,
            [
                BotEvent::Start,
                BotEvent::SessionReady,
                BotEvent::Disconnected(unverified()),
                BotEvent::SessionReady,
                BotEvent::Disconnected(unverified()),
                BotEvent::SessionReady,
                BotEvent::RetryDue,
                BotEvent::Start,
            ],
        );

        assert_eq!(state, failed(FailReason::Auth));
        assert_eq!(
            effects.iter().filter(|&&effect| effect == Connect).count(),
            2
        );
        assert_eq!(effects.last(), Some(&fail(FailReason::Auth)));
    }

    #[test]
    fn a_failed_fresh_session_request_keeps_the_next_request_fresh() {
        let (state, effects) = run(
            connecting(1, false),
            [
                BotEvent::Disconnected(DisconnectReason::AuthRejected),
                BotEvent::SessionUnavailable { retryable: true },
                BotEvent::RetryDue,
            ],
        );

        assert_eq!(state, awaiting(2, true));
        assert_eq!(effects.last(), Some(&request(true)));
    }

    /// The requests in `effects`, each by whether it was fresh.
    fn requests(effects: &[Effect]) -> Vec<bool> {
        effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::RequestSession { fresh } => Some(*fresh),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_refused_logins_requests_stay_fresh_through_its_backoffs_until_a_session_arrives() {
        let (state, effects) = run(
            BotState::Stopped,
            [
                BotEvent::Start,
                BotEvent::SessionReady,
                BotEvent::Disconnected(DisconnectReason::AuthRejected),
                BotEvent::SessionUnavailable { retryable: true },
                BotEvent::RetryDue,
                BotEvent::SessionUnavailable { retryable: true },
                BotEvent::RetryDue,
                BotEvent::SessionReady,
                BotEvent::Disconnected(DisconnectReason::AuthRejected),
            ],
        );

        // The fresh session was rejected too: §6 row 5's one fresh token.
        assert_eq!(state, failed(FailReason::Auth));
        assert_eq!(requests(&effects), [false, true, true, true]);
        assert_eq!(count(&effects, Connect), 2);
    }

    #[test]
    fn after_a_fresh_session_a_failed_attempt_asks_without_fresh() {
        let (state, effects) = run(
            awaiting(2, true),
            [
                BotEvent::SessionReady,
                BotEvent::ConnectFailed(ConnectFailure::Refused),
                BotEvent::RetryDue,
            ],
        );

        assert_eq!(state, awaiting(3, false));
        assert_eq!(requests(&effects), [false]);
    }

    #[rstest]
    #[case::stopped(BotState::Stopped, |e: &BotEvent| {
        matches!(e, BotEvent::Start | BotEvent::CrashLoop)
    })]
    #[case::awaiting_session(awaiting(2, false), |e: &BotEvent| {
        matches!(
            e,
            BotEvent::Stop
                | BotEvent::SessionReady
                | BotEvent::SessionUnavailable { .. }
                | BotEvent::CrashLoop
        )
    })]
    #[case::connecting(connecting(2, false), |e: &BotEvent| {
        matches!(
            e,
            BotEvent::Stop
                | BotEvent::Joined
                | BotEvent::ConnectFailed(_)
                | BotEvent::Disconnected(_)
                | BotEvent::WatchdogTimeout
                | BotEvent::SessionClosed
                | BotEvent::CrashLoop
        )
    })]
    #[case::online(online(2), |e: &BotEvent| {
        matches!(
            e,
            BotEvent::Stop
                | BotEvent::Died
                | BotEvent::ConnectFailed(_)
                | BotEvent::Disconnected(_)
                | BotEvent::WatchdogTimeout
                | BotEvent::SessionClosed
                | BotEvent::CrashLoop
        )
    })]
    #[case::backoff(backoff(2), |e: &BotEvent| {
        matches!(e, BotEvent::Stop | BotEvent::RetryDue | BotEvent::CrashLoop)
    })]
    #[case::paused(paused(), |e: &BotEvent| {
        matches!(e, BotEvent::Resume | BotEvent::CrashLoop)
    })]
    #[case::failed(failed(FailReason::Auth), |e: &BotEvent| {
        matches!(e, BotEvent::Reset | BotEvent::CrashLoop)
    })]
    #[case::stopping(stopping(false), |e: &BotEvent| {
        matches!(e, BotEvent::Start | BotEvent::SessionClosed | BotEvent::CrashLoop)
    })]
    #[case::restarting(stopping(true), |e: &BotEvent| {
        matches!(e, BotEvent::Stop | BotEvent::SessionClosed | BotEvent::CrashLoop)
    })]
    fn other_events_change_nothing(
        #[case] state: BotState,
        #[case] handled: fn(&BotEvent) -> bool,
    ) {
        for event in all_events().into_iter().filter(|event| !handled(event)) {
            assert_eq!(apply(state, event.clone()), to(state, &[]), "{event:?}");
        }
    }

    // Kicks that couldn't be read (ADR-0062).

    const ONCE: UnreadKicks = UnreadKicks::COUNTS[1];
    const TWICE: UnreadKicks = UnreadKicks::COUNTS[2];

    fn kick_unread() -> BotEvent {
        BotEvent::Disconnected(DisconnectReason::KickUnread)
    }

    #[rstest]
    #[case::the_first_while_connecting(
        connecting(2, false),
        to(backoff(2).after(ONCE), &[Disconnect, RecordFailure, long_wait()])
    )]
    #[case::the_second(
        connecting(2, true).after(ONCE),
        to(backoff(2).after(TWICE), &[Disconnect, RecordFailure, long_wait()])
    )]
    #[case::the_third(
        connecting(2, false).after(TWICE),
        to(failed(FailReason::KickUnread), &[Disconnect, fail(FailReason::KickUnread)])
    )]
    #[case::the_first_while_online(
        online(2),
        to(backoff(2).after(ONCE), &[StopMode, Disconnect, RecordFailure, long_wait()])
    )]
    // The join alone doesn't start the count again: a server that kicks the
    // bot right after every join, or a player it kicks each time it comes
    // back, would never stop it.
    #[case::the_third_right_after_a_join(
        online(2).after(TWICE),
        to(
            failed(FailReason::KickUnread),
            &[StopMode, Disconnect, fail(FailReason::KickUnread)]
        )
    )]
    #[case::the_first_again_after_the_stable_period(
        stable_online(2).after(TWICE),
        to(backoff(1).after(ONCE), &[StopMode, Disconnect, RecordSuccess, long_wait()])
    )]
    fn a_kick_that_couldnt_be_read_waits_long_and_the_third_in_a_row_fails_the_bot(
        #[case] state: BotState,
        #[case] expected: Transition,
    ) {
        assert_eq!(apply(state, kick_unread()), expected);
    }

    /// The user's case: a server that restarts with a styled message keeps
    /// no bot offline for good, one that never stops kicking doesn't get
    /// a bot for ever, and only a Reset starts it anew.
    #[test]
    fn three_unreadable_kicks_in_a_row_stop_the_bot_until_its_reset() {
        let kicked = || [BotEvent::RetryDue, BotEvent::SessionReady, kick_unread()];
        let (after_two, _) = run(
            BotState::Stopped,
            [BotEvent::Start, BotEvent::SessionReady, kick_unread()]
                .into_iter()
                .chain(kicked()),
        );

        let (after_three, effects) = run(after_two, kicked());
        let (ignored, none) = run(after_three, [BotEvent::RetryDue, BotEvent::Start]);
        let (reset, _) = run(ignored, [BotEvent::Reset]);

        assert_eq!(after_two, backoff(2).after(TWICE));
        assert_eq!(after_three, failed(FailReason::KickUnread));
        assert_eq!(effects.last(), Some(&fail(FailReason::KickUnread)));
        assert_eq!((ignored, none), (after_three, vec![]));
        assert_eq!(reset, awaiting(1, false));
    }

    /// The way to the next session: nothing on it is an end the server had
    /// a say in, so nothing on it changes the count, and a wait on it is as
    /// long.
    #[rstest]
    #[case::retry_due(backoff(3), BotEvent::RetryDue, to(awaiting(4, false).after(TWICE), &[request(false)]))]
    #[case::session_ready(awaiting(3, false), BotEvent::SessionReady, to(connecting(3, false).after(TWICE), &[Connect]))]
    #[case::session_unavailable(
        awaiting(3, true),
        BotEvent::SessionUnavailable { retryable: true },
        to(fresh_backoff(3).after(TWICE), &[long_wait()])
    )]
    #[case::joined(
        connecting(3, false),
        BotEvent::Joined,
        to(
            BotState::Online { since: at(NOW), attempt: n(3), unread_kicks: TWICE, restarts: Restarts::NONE, hangs: Hangs::NONE },
            &[StartMode]
        )
    )]
    #[case::died(online(3), BotEvent::Died, to(online(3).after(TWICE), &[Respawn]))]
    fn the_count_goes_on_to_the_next_session(
        #[case] state: BotState,
        #[case] event: BotEvent,
        #[case] expected: Transition,
    ) {
        assert_eq!(apply(state.after(TWICE), event), expected);
    }

    /// Every other end of a session is as it would be without the kicks
    /// before it, and starts the count again: a readable duplicate login
    /// pauses the bot at once, a ban fails it, a lost connection backs off
    /// as ever.
    #[rstest]
    fn any_other_end_of_a_session_is_unchanged_and_starts_the_count_again(
        #[values(connecting(2, false), connecting(2, true), online(2), stable_online(2))]
        state: BotState,
        #[values(ONCE, TWICE)] kicks: UnreadKicks,
    ) {
        let ends = all_events()
            .into_iter()
            .filter(|event| {
                !matches!(event, BotEvent::Joined | BotEvent::Died) && *event != kick_unread()
            })
            .chain(
                reasons()
                    .into_iter()
                    .filter(|reason| *reason != DisconnectReason::KickUnread)
                    .map(BotEvent::Disconnected),
            );
        for end in ends {
            let before = apply(state, end.clone());
            if before.state == state {
                continue;
            }
            assert_eq!(apply(state.after(kicks), end.clone()), before, "{end:?}");
        }
    }

    #[rstest]
    #[case::connecting(connecting(2, false), to(paused(), &[Disconnect, pause()]))]
    #[case::online(online(2), to(paused(), &[StopMode, Disconnect, pause()]))]
    fn a_readable_duplicate_login_pauses_the_bot_at_once_after_an_unreadable_kick(
        #[case] state: BotState,
        #[case] expected: Transition,
    ) {
        let event = BotEvent::Disconnected(duplicate_login());

        assert_eq!(apply(state.after(ONCE), event), expected);
    }

    #[test]
    fn a_deliberate_start_begins_without_kicks() {
        for (state, event) in [
            (failed(FailReason::KickUnread), BotEvent::Reset),
            (paused(), BotEvent::Resume),
            (BotState::Stopped, BotEvent::Start),
        ] {
            assert_eq!(
                apply(state, event),
                to(awaiting(1, false), &[ResetBreaker, request(false)])
            );
        }
    }

    // Sessions that hung (P18.49).

    const HUNG: FailReason = FailReason::ConnectionHung;

    #[rstest]
    #[case::the_first_while_connecting(
        connecting(2, false),
        to(backoff(2).hung(hangs_at(&[NOW])), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::the_second_while_connecting(
        connecting(2, true).hung(hangs_at(&[NOW - 60])),
        to(backoff(2).hung(hangs_at(&[NOW - 60, NOW])), &[Disconnect, RecordFailure, retry(2)])
    )]
    #[case::the_third_while_connecting(
        connecting(2, false).hung(hangs_at(&[NOW - 60, NOW - 30])),
        to(failed(HUNG), &[Disconnect, fail(HUNG)])
    )]
    #[case::the_first(
        online(2),
        to(backoff(2).hung(hangs_at(&[NOW])), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    #[case::the_second(
        online(2).hung(hangs_at(&[NOW - 60])),
        to(
            backoff(2).hung(hangs_at(&[NOW - 60, NOW])),
            &[StopMode, Disconnect, RecordFailure, retry(2)]
        )
    )]
    #[case::the_third(
        online(2).hung(hangs_at(&[NOW - 60, NOW - 30])),
        to(failed(HUNG), &[StopMode, Disconnect, fail(HUNG)])
    )]
    // A session that lasted the stable period starts the attempts again, as
    // ever, but not the hangs.
    #[case::the_second_after_the_stable_period(
        stable_online(2).hung(hangs_at(&[NOW - 600])),
        to(
            backoff(1).hung(hangs_at(&[NOW - 600, NOW])),
            &[StopMode, Disconnect, RecordSuccess, retry(1)]
        )
    )]
    #[case::the_third_after_the_stable_period(
        stable_online(2).hung(hangs_at(&[NOW - 1_200, NOW - 600])),
        to(failed(HUNG), &[StopMode, Disconnect, RecordSuccess, fail(HUNG)])
    )]
    #[case::the_third_exactly_an_hour_after_the_first(
        online(2).hung(hangs_at(&[NOW - 3_600, NOW - 60])),
        to(failed(HUNG), &[StopMode, Disconnect, fail(HUNG)])
    )]
    #[case::the_third_after_the_first_ones_hour(
        online(2).hung(hangs_at(&[NOW - 3_601, NOW - 60])),
        to(
            backoff(2).hung(hangs_at(&[NOW - 60, NOW])),
            &[StopMode, Disconnect, RecordFailure, retry(2)]
        )
    )]
    #[case::the_third_after_both_ones_hours(
        online(2).hung(hangs_at(&[NOW - 7_200, NOW - 3_601])),
        to(backoff(2).hung(hangs_at(&[NOW])), &[StopMode, Disconnect, RecordFailure, retry(2)])
    )]
    fn a_hang_backs_off_as_ever_and_the_third_within_an_hour_fails_the_bot(
        #[case] state: BotState,
        #[case] expected: Transition,
    ) {
        assert_eq!(apply(state, BotEvent::WatchdogTimeout), expected);
    }

    /// The way from one session's end into the next session.
    fn back_in() -> [BotEvent; 3] {
        [BotEvent::RetryDue, BotEvent::SessionReady, BotEvent::Joined]
    }

    fn silent() -> BotEvent {
        BotEvent::Disconnected(DisconnectReason::LivenessTimeout)
    }

    /// The user's case: a bot whose sessions keep hanging stops, and only a
    /// Reset starts it again, with no hang behind it.
    #[test]
    fn three_hangs_within_an_hour_stop_the_bot_until_its_reset() {
        let (after_two, _) = run(
            online(1),
            [BotEvent::WatchdogTimeout]
                .into_iter()
                .chain(back_in())
                .chain([BotEvent::WatchdogTimeout]),
        );

        let (after_three, effects) = run(
            after_two,
            back_in().into_iter().chain([BotEvent::WatchdogTimeout]),
        );
        let (ignored, none) = run(after_three, [BotEvent::RetryDue, BotEvent::Start]);
        let (reset, _) = run(ignored, [BotEvent::Reset]);

        assert_eq!(after_two, backoff(2).hung(hangs_at(&[NOW, NOW + 4])));
        assert_eq!(after_three, failed(HUNG));
        assert_eq!(effects.last(), Some(&fail(HUNG)));
        assert_eq!((ignored, none), (after_three, vec![]));
        assert_eq!(reset, awaiting(1, false));
    }

    /// The user's rule: a server that froze or a dead link says nothing about
    /// the bot's session, so three of those within an hour stop nothing.
    #[test]
    fn a_server_that_went_silent_never_counts() {
        let mut state = online(1);
        for _ in 0..10 {
            let (after, effects) = run(state, [silent()]);
            assert!(is_a_retry(effects.last().unwrap()), "{effects:?}");
            assert_eq!(after.hangs(), Some(Hangs::NONE));
            (state, _) = run(after, back_in());
        }
    }

    #[test]
    fn between_silent_servers_only_the_hangs_count() {
        let ends = |state, hangs: &[bool]| {
            let events = hangs.iter().flat_map(|&hung| {
                let end = if hung {
                    BotEvent::WatchdogTimeout
                } else {
                    silent()
                };
                [end].into_iter().chain(back_in())
            });
            run(state, events).0
        };

        let two = ends(online(1), &[false, true, false, false, true, false]);
        let three = ends(two, &[false, true]);

        assert_eq!(two.hangs(), Some(hangs_at(&[NOW + 4, NOW + 16])));
        assert_eq!(three, failed(HUNG));
    }

    /// Whatever ends a session between two hangs, and whatever happens on the
    /// way to the next one, does what it did and leaves the hangs alone.
    #[rstest]
    fn nothing_but_a_hang_changes_the_hangs(
        #[values(
            awaiting(2, false),
            awaiting(2, true),
            connecting(2, false),
            connecting(2, true),
            online(2),
            stable_online(2),
            backoff(2),
            fresh_backoff(2)
        )]
        state: BotState,
    ) {
        let so_far = hangs_at(&[NOW - 60, NOW - 30]);
        let hung = |event: &BotEvent| {
            matches!(
                event,
                BotEvent::WatchdogTimeout
                    | BotEvent::Disconnected(DisconnectReason::WatchdogTimeout)
            )
        };
        let events = all_events()
            .into_iter()
            .chain(reasons().into_iter().map(BotEvent::Disconnected))
            .filter(|event| !hung(event));
        for event in events {
            let without = apply(state, event.clone());
            let with = apply(state.hung(so_far), event.clone());

            assert_eq!(
                with,
                to(without.state.hung(so_far), &without.effects),
                "{event:?}"
            );
        }
    }

    #[test]
    fn a_deliberate_start_begins_without_hangs() {
        let so_far = hangs_at(&[NOW - 60, NOW - 30]);
        for (state, events) in [
            (failed(HUNG), vec![BotEvent::Reset]),
            (paused(), vec![BotEvent::Resume]),
            (
                backoff(2).hung(so_far),
                vec![BotEvent::Stop, BotEvent::Start],
            ),
            (
                online(2).hung(so_far),
                vec![BotEvent::Stop, BotEvent::Start, BotEvent::SessionClosed],
            ),
        ] {
            assert_eq!(run(state, events).0, awaiting(1, false), "{state:?}");
        }
    }

    /// The two counts don't mix: a kick that couldn't be read leaves the
    /// hangs alone, and to the kicks in a row a hang is what it was, any
    /// other end of a session.
    #[test]
    fn hangs_and_unreadable_kicks_are_counted_apart() {
        let hung = hangs_at(&[NOW - 60]);

        assert_eq!(
            apply(online(2).hung(hung).after(ONCE), kick_unread()).state,
            backoff(2).hung(hung).after(TWICE)
        );
        assert_eq!(
            apply(online(2).hung(hung).after(TWICE), kick_unread()).state,
            failed(FailReason::KickUnread)
        );
        assert_eq!(
            apply(online(2).hung(hung).after(TWICE), BotEvent::WatchdogTimeout).state,
            backoff(2).hung(hangs_at(&[NOW - 60, NOW]))
        );
    }

    // A Bedrock bot's server (ADR-0082; the user's decisions in ADR-0067,
    // part F).

    const KICKED: FailReason = FailReason::Kicked;
    const FIRST: Restarts = Restarts::COUNTS[1];
    const SECOND: Restarts = Restarts::COUNTS[2];
    const THIRD: Restarts = Restarts::COUNTS[3];

    fn shutdown() -> BotEvent {
        BotEvent::Disconnected(kick("multiplayer.disconnect.server_shutdown"))
    }

    /// The wait before each try to get back to a server that shut down.
    fn try_wait() -> Effect {
        Effect::ScheduleRetryIn {
            wait: Restarts::WAIT,
        }
    }

    /// Every way a server turns a bot away that isn't one of the known ones.
    fn put_off() -> Vec<DisconnectReason> {
        vec![
            plain_text_kick(),
            DisconnectReason::kicked(None, ""),
            kick("multiplayer.disconnect.server_full"),
            kick("multiplayer.disconnect.idling"),
            kick("multiplayer.disconnect.kicked"),
            kick("multiplayer.disconnect.something_new"),
            unverified(),
            DisconnectReason::KickUnread,
            DisconnectReason::Transferred(Transfer::read("mc.example.com", "19132")),
        ]
    }

    #[rstest]
    #[case::connecting(connecting(2, false), &[Disconnect, fail(KICKED)])]
    #[case::connecting_with_a_fresh_session(connecting(2, true), &[Disconnect, fail(KICKED)])]
    #[case::online(online(2), &[StopMode, Disconnect, fail(KICKED)])]
    #[case::online_for_long(
        stable_online(2),
        &[StopMode, Disconnect, RecordSuccess, fail(KICKED)]
    )]
    fn a_kick_or_a_transfer_stops_a_bedrock_bot_at_the_first(
        #[case] state: BotState,
        #[case] effects: &[Effect],
        #[values(Restarts::NONE, FIRST, THIRD)] count: Restarts,
    ) {
        for reason in put_off() {
            assert_eq!(
                apply_bedrock(state.on_try(count), BotEvent::Disconnected(reason.clone())),
                to(failed(KICKED), effects),
                "{reason:?}"
            );
        }
    }

    /// What stops or pauses a Java bot does the same to a Bedrock bot, and so
    /// does everything that isn't the end of a session.
    #[rstest]
    fn everything_else_is_as_for_a_java_bot(
        #[values(
            BotState::Stopped,
            awaiting(2, false),
            connecting(2, false),
            online(2),
            stable_online(2),
            backoff(2),
            paused(),
            failed(FailReason::Auth),
            stopping(false),
            stopping(true)
        )]
        state: BotState,
    ) {
        let other = [
            put_off(),
            vec![kick("multiplayer.disconnect.server_shutdown")],
        ]
        .concat();
        let events = all_events()
            .into_iter()
            .chain(reasons().into_iter().map(BotEvent::Disconnected))
            .filter(|event| {
                !matches!(event, BotEvent::Disconnected(reason) if other.contains(reason)
                || matches!(
                    reason,
                    DisconnectReason::Transferred(_) | DisconnectReason::ServerBansTranslators
                ))
            });
        for event in events {
            assert_eq!(
                apply_bedrock(state, event.clone()),
                apply(state, event.clone()),
                "{event:?}"
            );
        }
    }

    #[rstest]
    #[case::before_the_first_try(
        connecting(2, false),
        to(backoff(2).on_try(FIRST), &[Disconnect, RecordFailure, try_wait()])
    )]
    #[case::on_the_first(
        connecting(2, false).on_try(FIRST),
        to(backoff(2).on_try(SECOND), &[Disconnect, RecordFailure, try_wait()])
    )]
    #[case::on_the_second(
        connecting(2, false).on_try(SECOND),
        to(backoff(2).on_try(THIRD), &[Disconnect, RecordFailure, try_wait()])
    )]
    #[case::on_the_third(
        connecting(2, false).on_try(THIRD),
        to(failed(KICKED), &[Disconnect, fail(KICKED)])
    )]
    #[case::while_online(
        online(2),
        to(backoff(2).on_try(FIRST), &[StopMode, Disconnect, RecordFailure, try_wait()])
    )]
    // As with the unreadable kicks, the join alone doesn't start the count
    // again: a server that shuts down on every join would never stop the bot.
    #[case::right_after_the_join_of_the_second_try(
        online(2).on_try(SECOND),
        to(backoff(2).on_try(THIRD), &[StopMode, Disconnect, RecordFailure, try_wait()])
    )]
    #[case::right_after_the_join_of_the_third_try(
        online(2).on_try(THIRD),
        to(failed(KICKED), &[StopMode, Disconnect, fail(KICKED)])
    )]
    // A server that restarts every night keeps its bot.
    #[case::after_the_stable_period(
        stable_online(2).on_try(THIRD),
        to(backoff(1).on_try(FIRST), &[StopMode, Disconnect, RecordSuccess, try_wait()])
    )]
    fn a_server_that_shuts_down_gets_a_bedrock_bot_back_three_times(
        #[case] state: BotState,
        #[case] expected: Transition,
    ) {
        assert_eq!(apply_bedrock(state, shutdown()), expected);
    }

    /// "A server that's still away counts as a try."
    #[rstest]
    fn a_try_that_doesnt_get_the_bot_online_is_used_up(
        #[values(
            BotEvent::ConnectFailed(ConnectFailure::Refused),
            BotEvent::ConnectFailed(ConnectFailure::TimedOut),
            BotEvent::Disconnected(DisconnectReason::ConnectionClosed),
            BotEvent::Disconnected(DisconnectReason::LivenessTimeout),
            BotEvent::SessionClosed,
            BotEvent::WatchdogTimeout
        )]
        end: BotEvent,
    ) {
        let hangs = if end == BotEvent::WatchdogTimeout {
            hangs_at(&[NOW])
        } else {
            Hangs::NONE
        };
        let on = |count| connecting(3, false).on_try(count);
        let again = |count| {
            to(
                backoff(3).on_try(count).hung(hangs),
                &[Disconnect, RecordFailure, try_wait()],
            )
        };

        assert_eq!(apply_bedrock(on(FIRST), end.clone()), again(SECOND));
        assert_eq!(apply_bedrock(on(SECOND), end.clone()), again(THIRD));
        assert_eq!(
            apply_bedrock(on(THIRD), end),
            to(failed(KICKED), &[Disconnect, fail(KICKED)])
        );
    }

    /// Every event that says an attempt ended before the server was asked.
    fn not_asked() -> Vec<BotEvent> {
        [
            ConnectFailure::TranslatorUnavailable,
            ConnectFailure::HostUnavailable,
        ]
        .into_iter()
        .flat_map(|failure| {
            [
                BotEvent::ConnectFailed(failure),
                BotEvent::Disconnected(DisconnectReason::ConnectFailed { failure }),
            ]
        })
        .collect()
    }

    /// The server had no say in it, so the try is still there, the third too.
    /// The bot waits for the next attempt as it did for this one.
    #[rstest]
    #[case::on_no_try(Restarts::NONE, retry(3))]
    #[case::on_the_first(FIRST, try_wait())]
    #[case::on_the_second(SECOND, try_wait())]
    #[case::on_the_third(THIRD, try_wait())]
    fn an_attempt_that_never_left_the_bots_machine_uses_up_no_try(
        #[case] count: Restarts,
        #[case] wait: Effect,
    ) {
        for event in not_asked() {
            assert_eq!(
                apply_bedrock(connecting(3, false).on_try(count), event.clone()),
                to(backoff(3).on_try(count), &[Disconnect, RecordFailure, wait]),
                "{event:?}"
            );
        }
    }

    /// The bot is never at such a server, whoever starts it: each Reset asks
    /// the translator once more, which says the same, and nothing else brings
    /// the bot back.
    #[rstest]
    fn a_server_that_bans_translators_stops_the_bot_at_every_start(
        #[values(Restarts::NONE, THIRD)] count: Restarts,
    ) {
        let end = || BotEvent::Disconnected(DisconnectReason::ServerBansTranslators);
        let reason = permanent(PermanentKind::ServerBansTranslators);
        let stopped = || to(failed(reason), &[Disconnect, fail(reason)]);

        assert_eq!(
            apply_bedrock(connecting(1, false).on_try(count), end()),
            stopped()
        );
        for event in all_events() {
            if event != BotEvent::Reset && event != BotEvent::CrashLoop {
                assert_eq!(
                    apply_bedrock(failed(reason), event.clone()),
                    to(failed(reason), &[]),
                    "{event:?}"
                );
            }
        }
        assert_eq!(
            apply_bedrock(failed(reason), BotEvent::Reset),
            to(awaiting(1, false), &[ResetBreaker, request(false)])
        );
        assert_eq!(
            apply_bedrock(awaiting(1, false), BotEvent::SessionReady),
            to(connecting(1, false), &[Connect])
        );
        assert_eq!(apply_bedrock(connecting(1, false), end()), stopped());
    }

    /// A login that was turned down before any server was asked gets its one
    /// fresh login at once, as a Java bot's does, and that's still the same
    /// try. The second one stops the bot.
    #[test]
    fn a_fresh_login_belongs_to_the_same_try() {
        let refused = || BotEvent::Disconnected(DisconnectReason::AuthRejected);

        assert_eq!(
            apply_bedrock(connecting(3, false).on_try(SECOND), refused()),
            to(
                awaiting(3, true).on_try(SECOND),
                &[Disconnect, request(true)]
            )
        );
        assert_eq!(
            apply_bedrock(connecting(3, true).on_try(SECOND), refused()),
            to(
                failed(FailReason::Auth),
                &[Disconnect, fail(FailReason::Auth)]
            )
        );
    }

    /// Once the bot was back online and something else ended that, the server
    /// is no longer one that's restarting.
    #[rstest]
    fn another_end_after_the_join_starts_the_tries_again(
        #[values(online(2), stable_online(2))] state: BotState,
        #[values(FIRST, THIRD)] count: Restarts,
        #[values(
            BotEvent::ConnectFailed(ConnectFailure::Refused),
            BotEvent::Disconnected(DisconnectReason::ConnectionClosed),
            BotEvent::SessionClosed,
            BotEvent::WatchdogTimeout
        )]
        end: BotEvent,
    ) {
        let without = apply_bedrock(state, end.clone());

        assert!(matches!(without.state, BotState::Backoff { .. }));
        assert_eq!(apply_bedrock(state.on_try(count), end), without);
    }

    /// The way to the next try: nothing on it is an end the server had a say
    /// in, so the count stays, and a wait on it is as long.
    #[rstest]
    #[case::retry_due(backoff(3), BotEvent::RetryDue, awaiting(4, false), &[request(false)])]
    #[case::session_ready(awaiting(3, false), BotEvent::SessionReady, connecting(3, false), &[Connect])]
    #[case::session_unavailable(
        awaiting(3, false),
        BotEvent::SessionUnavailable { retryable: true },
        backoff(3),
        &[try_wait()]
    )]
    #[case::died(online(3), BotEvent::Died, online(3), &[Respawn])]
    fn the_tries_go_on_to_the_next_session(
        #[case] state: BotState,
        #[case] event: BotEvent,
        #[case] next: BotState,
        #[case] effects: &[Effect],
    ) {
        assert_eq!(
            apply_bedrock(state.on_try(SECOND), event),
            to(next.on_try(SECOND), effects)
        );
    }

    /// The user's words: "it waits a few minutes and tries again, 3 times at
    /// most". Three tries at a server that stays away, and only a Reset after
    /// them.
    #[test]
    fn a_bedrock_bot_tries_a_server_that_stays_away_three_times_and_stops() {
        let away = BotEvent::ConnectFailed(ConnectFailure::Refused);
        let a_try = [BotEvent::RetryDue, BotEvent::SessionReady, away];
        let mut state = apply_bedrock(online(1), shutdown()).state;
        let mut connects = 0;

        for event in core::iter::repeat_n(a_try, 10).flatten() {
            let next = apply_bedrock(state, event);
            connects += u32::from(next.effects.contains(&Connect));
            state = next.state;
        }

        assert_eq!(connects, 3);
        assert_eq!(state, failed(KICKED));
        assert_eq!(apply_bedrock(state, BotEvent::Start), to(state, &[]));
        assert_eq!(
            apply_bedrock(state, BotEvent::Reset),
            to(awaiting(1, false), &[ResetBreaker, request(false)])
        );
    }

    #[test]
    fn a_deliberate_start_begins_without_tries() {
        for (state, events) in [
            (
                backoff(2).on_try(SECOND),
                vec![BotEvent::Stop, BotEvent::Start],
            ),
            (
                online(2).on_try(SECOND),
                vec![BotEvent::Stop, BotEvent::Start, BotEvent::SessionClosed],
            ),
        ] {
            assert_eq!(run(state, events).0, awaiting(1, false), "{state:?}");
        }
    }

    // Property tests.

    fn attempt_strategy() -> impl Strategy<Value = NonZeroU32> {
        (1..=u32::MAX).prop_map(n)
    }

    fn time_strategy() -> impl Strategy<Value = DateTime<Utc>> {
        (0..=100_000_i64).prop_map(at)
    }

    fn fail_reason_strategy() -> impl Strategy<Value = FailReason> {
        prop_oneof![
            Just(permanent(PermanentKind::Banned)),
            Just(permanent(PermanentKind::NotWhitelisted)),
            Just(permanent(PermanentKind::WrongVersion)),
            Just(permanent(PermanentKind::AccountBanned)),
            Just(permanent(PermanentKind::MultiplayerDisabled)),
            Just(permanent(PermanentKind::ServerBansTranslators)),
            Just(FailReason::Auth),
            Just(FailReason::SessionDenied),
            Just(FailReason::CrashLoop),
            Just(FailReason::KickUnread),
            Just(FailReason::ConnectionHung),
            Just(FailReason::Kicked),
        ]
    }

    fn unread_kicks_strategy() -> impl Strategy<Value = UnreadKicks> {
        proptest::sample::select(UnreadKicks::COUNTS.to_vec())
    }

    fn restarts_strategy() -> impl Strategy<Value = Restarts> {
        proptest::sample::select(Restarts::COUNTS.to_vec())
    }

    /// The states of a Bedrock bot: it counts tries, and never an unreadable
    /// kick, which stops it.
    fn bedrock_state_strategy() -> impl Strategy<Value = BotState> {
        (state_strategy(), restarts_strategy())
            .prop_map(|(state, count)| state.after(UnreadKicks::NONE).on_try(count))
    }

    /// Steps of a Bedrock bot that is mostly on its way to a server which
    /// mostly shuts down or stays away.
    fn restarting_steps_strategy() -> impl Strategy<Value = Vec<(BotEvent, u64)>> {
        let event = prop_oneof![
            8 => Just(BotEvent::SessionReady),
            8 => Just(BotEvent::RetryDue),
            6 => Just(shutdown()),
            4 => Just(BotEvent::ConnectFailed(ConnectFailure::Refused)),
            2 => Just(BotEvent::ConnectFailed(ConnectFailure::TranslatorUnavailable)),
            3 => Just(BotEvent::Joined),
            2 => prop_oneof![Just(BotEvent::Start), Just(BotEvent::Reset)],
            1 => event_strategy(),
        ];
        proptest::collection::vec((event, 0..=400_u64), 0..100)
    }

    fn state_strategy() -> impl Strategy<Value = BotState> {
        let state = prop_oneof![
            Just(BotState::Stopped),
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, fresh)| {
                BotState::AwaitingSession {
                    attempt,
                    fresh,
                    unread_kicks: UnreadKicks::NONE,
                    restarts: Restarts::NONE,
                    hangs: Hangs::NONE,
                }
            }),
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, auth_retried)| {
                BotState::Connecting {
                    attempt,
                    auth_retried,
                    unread_kicks: UnreadKicks::NONE,
                    restarts: Restarts::NONE,
                    hangs: Hangs::NONE,
                }
            }),
            (time_strategy(), attempt_strategy()).prop_map(|(since, attempt)| BotState::Online {
                since,
                attempt,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            }),
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, fresh)| BotState::Backoff {
                attempt,
                fresh,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            }),
            Just(paused()),
            fail_reason_strategy().prop_map(failed),
            any::<bool>().prop_map(stopping),
        ];
        (state, unread_kicks_strategy(), hangs_strategy())
            .prop_map(|(state, kicks, hangs)| state.after(kicks).hung(hangs))
    }

    /// The states a bot backs off from, and `Backoff` itself.
    fn running_state_strategy() -> impl Strategy<Value = BotState> {
        let state = prop_oneof![
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, fresh)| {
                BotState::AwaitingSession {
                    attempt,
                    fresh,
                    unread_kicks: UnreadKicks::NONE,
                    restarts: Restarts::NONE,
                    hangs: Hangs::NONE,
                }
            }),
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, auth_retried)| {
                BotState::Connecting {
                    attempt,
                    auth_retried,
                    unread_kicks: UnreadKicks::NONE,
                    restarts: Restarts::NONE,
                    hangs: Hangs::NONE,
                }
            }),
            (time_strategy(), attempt_strategy()).prop_map(|(since, attempt)| BotState::Online {
                since,
                attempt,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            }),
            (attempt_strategy(), any::<bool>()).prop_map(|(attempt, fresh)| BotState::Backoff {
                attempt,
                fresh,
                unread_kicks: UnreadKicks::NONE,
                restarts: Restarts::NONE,
                hangs: Hangs::NONE,
            }),
        ];
        (state, unread_kicks_strategy(), hangs_strategy())
            .prop_map(|(state, kicks, hangs)| state.after(kicks).hung(hangs))
    }

    /// The events that end an attempt, and `RetryDue`.
    fn ending_event_strategy() -> impl Strategy<Value = BotEvent> {
        prop_oneof![
            any::<bool>().prop_map(|retryable| BotEvent::SessionUnavailable { retryable }),
            proptest::sample::select(CONNECT_FAILURES.to_vec()).prop_map(BotEvent::ConnectFailed),
            proptest::sample::select(reasons()).prop_map(BotEvent::Disconnected),
            Just(BotEvent::WatchdogTimeout),
            Just(BotEvent::SessionClosed),
            Just(BotEvent::RetryDue),
        ]
    }

    fn session_state_strategy() -> impl Strategy<Value = BotState> {
        state_strategy().prop_filter("a state with a session", |&state| has_session(state))
    }

    fn event_strategy() -> impl Strategy<Value = BotEvent> {
        prop_oneof![
            Just(BotEvent::Start),
            Just(BotEvent::Stop),
            Just(BotEvent::Reset),
            Just(BotEvent::Resume),
            Just(BotEvent::SessionReady),
            any::<bool>().prop_map(|retryable| BotEvent::SessionUnavailable { retryable }),
            Just(BotEvent::Joined),
            proptest::sample::select(CONNECT_FAILURES.to_vec()).prop_map(BotEvent::ConnectFailed),
            proptest::sample::select(reasons()).prop_map(BotEvent::Disconnected),
            Just(BotEvent::RetryDue),
            Just(BotEvent::WatchdogTimeout),
            Just(BotEvent::Died),
            Just(BotEvent::SessionClosed),
            Just(BotEvent::CrashLoop),
        ]
    }

    /// Events, each after a pause of up to 400 s, so sessions sometimes
    /// outlast the stable period.
    fn steps_strategy() -> impl Strategy<Value = Vec<(BotEvent, u64)>> {
        proptest::collection::vec((event_strategy(), 0..=400_u64), 0..100)
    }

    /// Steps of a bot that is mostly on its way to a server which mostly
    /// kicks it unreadably.
    fn kicking_steps_strategy() -> impl Strategy<Value = Vec<(BotEvent, u64)>> {
        let event = prop_oneof![
            6 => Just(BotEvent::SessionReady),
            6 => Just(BotEvent::RetryDue),
            6 => Just(kick_unread()),
            3 => Just(BotEvent::Joined),
            2 => prop_oneof![Just(BotEvent::Start), Just(BotEvent::Reset)],
            1 => event_strategy(),
        ];
        proptest::collection::vec((event, 0..=400_u64), 0..100)
    }

    /// Steps of a bot that mostly comes back online and then mostly hangs,
    /// over a few hours.
    fn hanging_steps_strategy() -> impl Strategy<Value = Vec<(BotEvent, u64)>> {
        let event = prop_oneof![
            6 => Just(BotEvent::SessionReady),
            6 => Just(BotEvent::RetryDue),
            6 => Just(BotEvent::WatchdogTimeout),
            4 => Just(BotEvent::Joined),
            2 => Just(silent()),
            2 => prop_oneof![Just(BotEvent::Start), Just(BotEvent::Reset)],
            1 => event_strategy(),
        ];
        proptest::collection::vec((event, 0..=600_u64), 0..100)
    }

    fn count(effects: &[Effect], effect: Effect) -> usize {
        effects.iter().filter(|&&e| e == effect).count()
    }

    fn notification(state: BotState) -> Option<BotNotification> {
        match state {
            BotState::Paused { reason } => Some(BotNotification::Paused { reason }),
            BotState::Failed { reason } => Some(BotNotification::Failed { reason }),
            _ => None,
        }
    }

    proptest! {
        #[test]
        fn stop_then_session_closed_ends_in_stopped(
            state in state_strategy(),
            now in time_strategy(),
        ) {
            let stop = transition(&state, BotEvent::Stop, now, &rules());
            let closed = transition(&stop.state, BotEvent::SessionClosed, now, &rules());

            if matches!(state, BotState::Paused { .. } | BotState::Failed { .. }) {
                prop_assert_eq!(stop, to(state, &[]));
                prop_assert_eq!(closed, to(state, &[]));
            } else {
                prop_assert_eq!(closed.state, BotState::Stopped);
                let disconnects =
                    count(&stop.effects, Disconnect) + count(&closed.effects, Disconnect);
                prop_assert_eq!(disconnects, usize::from(has_session(state)));
            }
        }

        #[test]
        fn failed_and_paused_never_connect_before_reset_or_resume(
            start in prop_oneof![Just(paused()), fail_reason_strategy().prop_map(failed)],
            steps in steps_strategy(),
        ) {
            let mut state = start;
            let mut now = at(0);
            for (event, pause) in steps {
                if matches!(event, BotEvent::Reset | BotEvent::Resume) {
                    break;
                }
                now = time::add(now, secs(pause));
                let next = transition(&state, event, now, &rules());
                prop_assert!(!next.effects.contains(&Connect));
                prop_assert!(
                    matches!(next.state, BotState::Paused { .. } | BotState::Failed { .. }),
                    "left Paused or Failed: {:?}",
                    next.state
                );
                state = next.state;
            }
        }

        #[test]
        fn never_connects_while_connecting_or_online(
            state in session_state_strategy(),
            event in event_strategy(),
            now in time_strategy(),
        ) {
            let next = transition(&state, event, now, &rules());
            prop_assert!(!next.effects.contains(&Connect));
        }

        #[test]
        fn connects_only_when_a_session_arrives(
            state in state_strategy(),
            event in event_strategy(),
            now in time_strategy(),
        ) {
            let next = transition(&state, event, now, &rules());
            if next.effects.contains(&Connect) {
                prop_assert!(
                    matches!(state, BotState::AwaitingSession { .. }),
                    "connected from {:?}",
                    state
                );
                prop_assert!(
                    matches!(next.state, BotState::Connecting { .. }),
                    "connected into {:?}",
                    next.state
                );
            }
        }

        #[test]
        fn attempt_counter_resets_after_the_stable_period(
            since in 0..=100_000_i64,
            attempt in attempt_strategy(),
            online_for in -1_000..=1_000_i64,
            stable_after in 1..=600_u64,
            reason in proptest::sample::select(reasons()),
        ) {
            prop_assume!(matches!(
                reason.classify(),
                DisconnectClass::Transient | DisconnectClass::AuthInvalid | DisconnectClass::Hung
            ));
            let hung = reason == DisconnectReason::WatchdogTimeout;
            let retry = RetryPolicy::try_new(secs(5), secs(300), secs(stable_after)).unwrap();
            let rules = BotRules::new(Edition::Java, retry, ConflictTexts::default());
            let state = BotState::Online { since: at(since), attempt, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs: Hangs::NONE };

            let next = transition(
                &state,
                BotEvent::Disconnected(reason),
                at(since + online_for),
                &rules,
            );

            let stable = u64::try_from(online_for).is_ok_and(|online_for| online_for >= stable_after);
            let expected = if stable { NonZeroU32::MIN } else { attempt };
            let hangs = if hung { hangs_at(&[since + online_for]) } else { Hangs::NONE };
            prop_assert_eq!(next.state, BotState::Backoff { attempt: expected, fresh: false, unread_kicks: UnreadKicks::NONE, restarts: Restarts::NONE, hangs });
        }

        #[test]
        fn sessions_and_modes_are_balanced(steps in steps_strategy()) {
            let mut state = BotState::Stopped;
            let mut now = at(0);
            let (mut sessions, mut modes) = (0_i64, 0_i64);
            for (event, pause) in steps {
                now = time::add(now, secs(pause));
                let next = transition(&state, event, now, &rules());
                for effect in &next.effects {
                    match effect {
                        Connect => sessions += 1,
                        Disconnect => sessions -= 1,
                        StartMode => modes += 1,
                        StopMode => modes -= 1,
                        _ => {}
                    }
                }
                state = next.state;
                prop_assert_eq!(sessions, i64::from(has_session(state)));
                prop_assert_eq!(modes, i64::from(matches!(state, BotState::Online { .. })));
            }
        }

        #[test]
        fn connects_are_bounded_by_retries_and_deliberate_starts(
            start in state_strategy(),
            steps in steps_strategy(),
        ) {
            let mut state = start;
            let mut now = at(0);
            let (mut connects, mut triggers) = (0_usize, 0_usize);
            for (event, pause) in steps {
                if matches!(
                    event,
                    BotEvent::Start | BotEvent::Reset | BotEvent::Resume | BotEvent::RetryDue
                ) {
                    triggers += 1;
                }
                now = time::add(now, secs(pause));
                let next = transition(&state, event, now, &rules());
                connects += count(&next.effects, Connect);
                state = next.state;
                prop_assert!(connects <= 2 * (1 + triggers));
            }
        }

        #[test]
        fn notifies_exactly_when_entering_paused_or_failed(
            state in state_strategy(),
            event in event_strategy(),
            now in time_strategy(),
        ) {
            let crash_loop = event == BotEvent::CrashLoop;
            let next = transition(&state, event, now, &rules());

            let notifications: Vec<_> = next
                .effects
                .iter()
                .filter_map(|effect| match effect {
                    Effect::Notify(notification) => Some(*notification),
                    _ => None,
                })
                .collect();
            let entered = next.state != state || crash_loop;
            let expected: Vec<_> =
                notification(next.state).filter(|_| entered).into_iter().collect();
            prop_assert_eq!(notifications, expected);
        }

        #[test]
        fn retries_follow_backoff_and_report_to_the_breaker(
            state in state_strategy(),
            event in event_strategy(),
            now in time_strategy(),
        ) {
            let next = transition(&state, event, now, &rules());

            let retries: Vec<_> = next
                .effects
                .iter()
                .filter(|effect| is_a_retry(effect))
                .copied()
                .collect();
            match next.state {
                BotState::Backoff { attempt, unread_kicks, .. } if next.state != state => {
                    let expected = if unread_kicks == UnreadKicks::NONE {
                        Effect::ScheduleRetry { attempt }
                    } else {
                        long_wait()
                    };
                    prop_assert_eq!(retries, vec![expected]);
                    let reports =
                        count(&next.effects, RecordFailure) + count(&next.effects, RecordSuccess);
                    prop_assert_eq!(reports, usize::from(has_session(state)));
                }
                _ => prop_assert!(retries.is_empty()),
            }

            let stable_exit = match state {
                BotState::Online { since, .. } => {
                    !matches!(next.state, BotState::Online { .. })
                        && policy().is_stable(since, now)
                }
                _ => false,
            };
            prop_assert_eq!(count(&next.effects, RecordSuccess), usize::from(stable_exit));
            prop_assert!(count(&next.effects, RecordFailure) <= 1);
            if let Some(position) = next.effects.iter().position(|&effect| effect == RecordFailure) {
                prop_assert!(
                    next.effects.get(position + 1).is_some_and(is_a_retry),
                    "RecordFailure without a retry: {:?}",
                    next.effects
                );
            }
        }

        // Weighted toward the states and events that back off: drawn from
        // every state and event, a fresh request meets a retryable answer too
        // rarely to catch a lost flag.
        #[test]
        fn a_backoff_is_fresh_exactly_when_it_follows_a_fresh_request(
            state in running_state_strategy(),
            event in ending_event_strategy(),
            now in time_strategy(),
        ) {
            let next = transition(&state, event, now, &rules());

            if let BotState::Backoff { fresh, .. } = next.state && next.state != state {
                let after_a_fresh_request = matches!(state, BotState::AwaitingSession { fresh: true, .. });
                prop_assert_eq!(fresh, after_a_fresh_request, "{:?} from {:?}", next.state, state);
            }
        }

        #[test]
        fn a_retry_asks_as_its_backoff_says(
            attempt in attempt_strategy(),
            fresh in any::<bool>(),
            unread_kicks in unread_kicks_strategy(),
            restarts in restarts_strategy(),
            hangs in hangs_strategy(),
        ) {
            let next = apply(BotState::Backoff { attempt, fresh, unread_kicks, restarts, hangs }, BotEvent::RetryDue);

            let expected = BotState::AwaitingSession { attempt: attempt.saturating_add(1), fresh, unread_kicks, restarts, hangs };
            prop_assert_eq!(next, to(expected, &[request(fresh)]));
        }

        /// Whatever else happens, a bot that wasn't started on purpose since
        /// has had fewer than three unreadable kicks in a row, counted here
        /// from the outside: a stable session or any other end starts them
        /// again.
        #[test]
        fn a_bot_goes_on_only_after_fewer_than_three_unreadable_kicks_in_a_row(
            steps in kicking_steps_strategy(),
        ) {
            let mut state = BotState::Stopped;
            let mut now = at(0);
            let mut kicks = 0_u8;
            for (event, pause) in steps {
                now = time::add(now, secs(pause));
                let next = transition(&state, event.clone(), now, &rules());
                let stable = matches!(
                    state,
                    BotState::Online { since, .. } if policy().is_stable(since, now)
                );
                if has_session(state) && !has_session(next.state) {
                    let so_far = if stable { 0 } else { kicks };
                    kicks = if event == kick_unread() { so_far + 1 } else { 0 };
                }
                if next.effects.contains(&ResetBreaker) {
                    kicks = 0;
                }
                state = next.state;
                if kicks == UnreadKicks::MOST {
                    prop_assert_eq!(state, failed(FailReason::KickUnread));
                    kicks = 0;
                } else if let Some(counted) = state.unread_kicks() {
                    prop_assert_eq!(counted.get(), kicks);
                }
            }
        }

        /// Nothing of a Bedrock bot's rules reaches a Java bot: no new reason
        /// stops it, it counts no try, and it waits for nothing it didn't wait
        /// for before.
        #[test]
        fn a_java_bot_never_meets_a_bedrock_bots_rules(
            state in state_strategy(),
            event in event_strategy(),
            now in time_strategy(),
        ) {
            let its_own = [KICKED, permanent(PermanentKind::ServerBansTranslators)];
            prop_assume!(!its_own.map(failed).contains(&state));
            let next = transition(&state, event, now, &rules());

            prop_assert!(!its_own.map(failed).contains(&next.state));
            prop_assert!(next.state.restarts().is_none_or(|count| count == Restarts::NONE));
            prop_assert!(!its_own.iter().any(|&reason| next.effects.contains(&fail(reason))));
            let long_waits = next
                .effects
                .iter()
                .filter(|effect| matches!(effect, Effect::ScheduleRetryIn { .. }))
                .count();
            let counted = matches!(
                next.state,
                BotState::Backoff { unread_kicks, .. } if unread_kicks != UnreadKicks::NONE
            );
            prop_assert_eq!(long_waits, usize::from(counted && next.state != state));
        }

        /// A Bedrock bot's server may still hold the session that ended, so
        /// whatever ended it, the bot never asks for the next one without a
        /// wait, and no wait is shorter than the 45 seconds. The one login
        /// that's asked for at once is for one no server ever saw.
        #[test]
        fn a_bedrock_bot_never_goes_back_without_a_wait(
            state in bedrock_state_strategy(),
            event in event_strategy(),
            now in time_strategy(),
        ) {
            let unseen = event == BotEvent::Disconnected(DisconnectReason::AuthRejected)
                && matches!(state, BotState::Connecting { auth_retried: false, .. });
            let next = transition(&state, event, now, &bedrock_rules());

            if has_session(state) && !has_session(next.state) && !unseen {
                let asks = next
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::RequestSession { .. }));
                prop_assert!(!asks, "it asks at once: {:?}", next);
            }
            for effect in &next.effects {
                if let Effect::ScheduleRetryIn { wait } = effect {
                    prop_assert!(*wait >= BotRules::BEDROCK_WAIT);
                }
            }
        }

        /// Whatever else happens, a Bedrock bot that wasn't started on purpose
        /// since has had at most three tries to get back to a server that shut
        /// down, counted here from the outside.
        #[test]
        fn a_bedrock_bot_goes_on_only_within_its_three_tries(
            steps in restarting_steps_strategy(),
        ) {
            let mut state = BotState::Stopped;
            let mut now = at(0);
            let mut tries = 0_u8;
            for (event, pause) in steps {
                now = time::add(now, secs(pause));
                let next = transition(&state, event.clone(), now, &bedrock_rules());
                if has_session(state) && !has_session(next.state) {
                    let stable = matches!(
                        state,
                        BotState::Online { since, .. } if policy().is_stable(since, now)
                    );
                    let trying = matches!(state, BotState::Connecting { .. }) && tries > 0;
                    tries = if event == shutdown() && stable {
                        1
                    } else if trying
                        && (event == BotEvent::Disconnected(DisconnectReason::AuthRejected)
                            || not_asked().contains(&event))
                    {
                        // The same try, with a fresh login or once more.
                        tries
                    } else if event == shutdown() || (trying && event != BotEvent::Stop) {
                        tries + 1
                    } else {
                        0
                    };
                }
                if next.effects.contains(&ResetBreaker) {
                    tries = 0;
                }
                state = next.state;
                if let Some(counted) = state.restarts() {
                    prop_assert_eq!(counted.get(), tries);
                    prop_assert!(tries <= 3);
                } else if tries == 4 && !matches!(state, BotState::Stopping { .. }) {
                    prop_assert!(
                        matches!(state, BotState::Failed { .. } | BotState::Paused { .. }),
                        "after a fourth end: {:?}",
                        state
                    );
                }
            }
        }

        /// Whatever else happens, a bot that wasn't started on purpose since
        /// has had fewer than three hangs within any hour, counted here from
        /// the outside.
        #[test]
        fn a_bot_goes_on_only_after_fewer_than_three_hangs_within_an_hour(
            steps in hanging_steps_strategy(),
        ) {
            let mut state = BotState::Stopped;
            let mut now = at(0);
            let mut hangs: Vec<DateTime<Utc>> = Vec::new();
            for (event, pause) in steps {
                now = time::add(now, secs(pause));
                let hung = has_session(state) && matches!(
                    event,
                    BotEvent::WatchdogTimeout
                        | BotEvent::Disconnected(DisconnectReason::WatchdogTimeout)
                );
                let next = transition(&state, event, now, &rules());
                if hung {
                    hangs.retain(|&hang| time::elapsed(hang, now) <= secs(3_600));
                    hangs.push(now);
                }
                if next.effects.contains(&ResetBreaker) {
                    hangs.clear();
                }
                state = next.state;
                if hung && hangs.len() == 3 {
                    prop_assert_eq!(state, failed(HUNG));
                    hangs.clear();
                } else {
                    prop_assert!(!hung || state != failed(HUNG));
                    if let Some(counted) = state.hangs() {
                        prop_assert!(counted.times().eq(hangs.iter().rev().copied()));
                    }
                }
            }
        }

        #[test]
        fn only_a_hang_or_a_deliberate_start_changes_the_hangs(
            state in state_strategy(),
            event in event_strategy(),
            now in time_strategy(),
        ) {
            prop_assume!(!matches!(
                event,
                BotEvent::WatchdogTimeout
                    | BotEvent::Disconnected(DisconnectReason::WatchdogTimeout)
            ));
            let next = transition(&state, event, now, &rules());

            if let (Some(before), Some(after)) = (state.hangs(), next.state.hangs()) {
                prop_assert_eq!(before, after);
            } else {
                prop_assert!(next.state.hangs().is_none_or(|hangs| hangs == Hangs::NONE));
            }
        }

        #[test]
        fn only_deliberate_starts_reset_the_breaker(
            state in state_strategy(),
            event in event_strategy(),
            now in time_strategy(),
        ) {
            let deliberate =
                matches!(event, BotEvent::Start | BotEvent::Reset | BotEvent::Resume);
            let next = transition(&state, event, now, &rules());

            let resets = count(&next.effects, ResetBreaker);
            prop_assert_eq!(resets, usize::from(deliberate && !next.effects.is_empty()));
        }
    }
}
