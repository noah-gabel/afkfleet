//! What the app asks of the agents' live streams (Plan.md P10.5, P10.6,
//! P10.10, P11.2, P11.3; ADR-0019, S27, S31, S41, S48, S57, R22; ADR-0020,
//! S5): to end one whose permission ended, what the server knows of one that
//! lives and of a bot it holds, a bot's latest report kept in memory, a
//! user's lifecycle command or chat line for the stream that holds a bot,
//! the answer to a session request for the stream that asked, and a
//! request for what a bot sees, answered from that stream only, and which
//! parts of a bot's live facts the stream that holds it should send.
//!
//! The gRPC port's `AgentRegistry` implements it, so the app reaches the
//! streams without knowing the port; a service calls [`LiveAgents::end`]
//! after its own commit, so a stream it misses finds the commit at its
//! hello's transaction.

use core::fmt;
use core::num::NonZeroU64;
use std::collections::HashMap;

use chrono::{DateTime, Utc};
use fleet_core::bot::{BotSnapshot, LastReport, LastState, Lifecycle};
use fleet_core::chat::ChatMessage;
use fleet_core::id::{AgentId, BotId, ChatRequestId};
use fleet_core::live::LiveParts;
use fleet_core::mc::{BedrockLogin, GrantedSession, SessionCredentials};
use fleet_core::placement::Runs;
use fleet_proto::control::ScreenOutcome;
use tokio::sync::oneshot;

/// Why an agent's permission to stream ended (S27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermissionEnd {
    /// The agent was disabled.
    Disabled,
    /// The certificate it connected with was revoked.
    CertificateRevoked,
    /// The certificate it connected with expired.
    CertificateExpired,
}

/// An agent's live stream, as the server knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveStream {
    /// When its hello was accepted, by the server's clock.
    pub connected_at: DateTime<Utc>,
    /// When the server last heard from the agent on it, by its clock.
    pub last_seen: DateTime<Utc>,
    /// What its hello said it runs (ADR-0036, D13; ADR-0071).
    pub runs: Runs,
}

/// A bot an agent's live stream holds assigned, as the server knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldBot {
    /// Since when the stream holds it, by the server's clock.
    pub since: DateTime<Utc>,
    /// Its latest report on this stream, if any.
    pub report: Option<BotSnapshot>,
    /// The stream's generation: a command goes only to this stream (S48).
    pub generation: u64,
}

/// A bot's latest report from a stream that held it or listed it, which the
/// server keeps in memory and writes only in transactions it commits anyway
/// (ADR-0019, S40).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatestReport {
    /// The stream's agent.
    pub agent: AgentId,
    /// The stream's generation.
    pub generation: u64,
    /// What it reported.
    pub snapshot: BotSnapshot,
    /// When the server received it, by its own clock.
    pub at: DateTime<Utc>,
}

impl LatestReport {
    /// The report as `bots.last_state` stores it.
    #[must_use]
    pub fn last(&self) -> LastReport {
        LastReport {
            state: LastState::from(self.snapshot.state),
            at: self.at,
        }
    }
}

/// Why a lifecycle command or a chat line didn't go to a stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CommandRefused {
    /// No live stream of the agent holds the bot assigned.
    #[error("no live stream holds the bot")]
    NotHeld,
    /// The stream ended meanwhile.
    #[error("the stream ended")]
    NotConnected,
    /// The stream's queue was full, which ends the stream: the agent
    /// connects again and resyncs.
    #[error("the stream's queue is full")]
    QueueFull,
    /// The message couldn't be written, which a command or a valid chat
    /// line never is.
    #[error("the message can't be written")]
    Unsendable,
}

/// The answer to a session request, for the stream that asked (P10.6;
/// ADR-0019, S3, S57). Its `Debug` shows a grant's kind and expiry, never
/// the token, the name or the UUID, as [`SessionOutcome`]'s does.
#[derive(Debug, Clone)]
pub struct SessionAnswer {
    /// The agent's own number of the request it answers.
    pub number: NonZeroU64,
    /// The bot the request asked for.
    pub bot: BotId,
    /// A grant or a denial.
    pub outcome: SessionOutcome,
}

/// What a session request gets. Its `Debug` shows a grant's kind and
/// expiry, never the token, the name or the UUID.
#[derive(Clone)]
pub enum SessionOutcome {
    /// The bot's session: an online account's token, an offline account's
    /// name, or a Bedrock account's login.
    Grant(GrantedSession),
    /// No session; `retryable` tells the agent whether asking again later
    /// may help, and a refusal that isn't fails the bot for good.
    Denied {
        /// Whether asking again later may help.
        retryable: bool,
    },
}

/// A grant's kind and expiry, or a denial's flag; never the token, the
/// name or the UUID (the threat model), like `MinecraftSession`.
impl fmt::Debug for SessionOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Grant(credentials) => f
                .debug_tuple("Grant")
                .field(&SessionKind(credentials))
                .finish(),
            Self::Denied { retryable } => f
                .debug_struct("Denied")
                .field("retryable", retryable)
                .finish(),
        }
    }
}

/// A session's kind, and the expiry of one that has any.
struct SessionKind<'a>(&'a GrantedSession);

impl fmt::Debug for SessionKind<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Every field is named here, so a new one has to be placed: shown or
        // hidden.
        match self.0 {
            GrantedSession::Java(SessionCredentials::Offline { username: _ }) => {
                f.debug_struct("Offline").finish_non_exhaustive()
            }
            GrantedSession::Java(SessionCredentials::Online {
                username: _,
                uuid: _,
                access_token: _,
                expires_at,
            }) => f
                .debug_struct("Online")
                .field("expires_at", expires_at)
                .finish_non_exhaustive(),
            GrantedSession::Bedrock(BedrockLogin {
                token: _,
                key: _,
                device_id: _,
                gamertag: _,
                expires_at,
            }) => f
                .debug_struct("Bedrock")
                .field("expires_at", expires_at)
                .finish_non_exhaustive(),
        }
    }
}

/// Why a session request's answer didn't go to its stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AnswerRefused {
    /// A grant's stream doesn't hold the bot assigned any more.
    #[error("the stream doesn't hold the bot")]
    NotHeld,
    /// The stream ended, or another one replaced it.
    #[error("the stream ended")]
    NotConnected,
    /// The stream's queue was full, which ends the stream.
    #[error("the stream's queue is full")]
    QueueFull,
    /// The answer couldn't be written, or is larger than an agent reads.
    #[error("the answer can't be written")]
    Unsendable,
}

/// Why a screen request didn't go to a stream (Plan.md P16.20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ScreenRefused {
    /// No live stream of the agent holds the bot assigned.
    #[error("no live stream holds the bot")]
    NotHeld,
    /// The stream ended meanwhile.
    #[error("the stream ended")]
    NotConnected,
    /// The stream's agent runs a script API level below 2, and would end
    /// its stream on a message it can't read: it's never sent one.
    #[error("the stream's agent doesn't read screen requests")]
    AgentTooOld,
    /// As many screen requests wait on the stream as it takes.
    #[error("as many screen requests wait on the stream as it takes")]
    Busy,
    /// The stream's queue was full, which ends the stream.
    #[error("the stream's queue is full")]
    QueueFull,
    /// The request couldn't be written, which a valid one never is.
    #[error("the request can't be written")]
    Unsendable,
}

/// Where a bot's live facts come from: the live stream that holds it
/// assigned, and which of the bot's placements there it is (Plan.md P18.7;
/// ADR-0063, F8). Facts from another stream, or from the same stream before
/// the bot was let go and given back, have another source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactsSource {
    /// The stream's agent.
    pub agent: AgentId,
    /// The stream's generation.
    pub generation: u64,
    /// The number of this placement, never given twice: a watch doesn't
    /// survive an `Unassign` followed by an `Assign`.
    pub placement: u64,
    /// The facts level the stream's hello named: 0 for an agent from before
    /// live facts, which is never sent a watch.
    pub level: u32,
}

/// Why a watch of a bot's live facts didn't go to a stream (Plan.md P18.7;
/// ADR-0063, F5, F7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WatchRefused {
    /// No live stream of the agent holds the bot assigned.
    #[error("no live stream holds the bot")]
    NotHeld,
    /// The stream ended meanwhile.
    #[error("the stream ended")]
    NotConnected,
    /// The stream's hello named no facts level, and its agent would end
    /// its stream on a message it can't read: it's never sent one.
    #[error("the stream's agent doesn't send live facts")]
    AgentTooOld,
    /// Half the stream's queue waits already: a watch takes no more of it,
    /// so no viewer can fill it, which would end the stream. The stream goes
    /// on, with the watch it had; ask again later.
    #[error("the stream has no room for a watch now")]
    Busy,
    /// The watch couldn't be written, which a valid one never is.
    #[error("the watch can't be written")]
    Unsendable,
}

/// Where a screen request's answer comes, from the stream it went to only:
/// closed unanswered when that stream ends.
pub type ScreenWait = oneshot::Receiver<ScreenOutcome>;

/// The agents' live streams; see the [module docs](self).
pub trait LiveAgents: Send + Sync + fmt::Debug {
    /// Ends `agent`'s stream for `reason`, its last message the matching
    /// `Reject`, and nothing queued goes out after this call; or, while its
    /// hello is being accepted, makes sure it's never welcomed. Whether
    /// there was one.
    fn end(&self, agent: AgentId, reason: PermissionEnd) -> bool;

    /// `agent`'s live stream, if it has one.
    fn live(&self, agent: AgentId) -> Option<LiveStream>;

    /// What each live stream's hello said its agent runs, in no order: none
    /// while no stream is live. A bot's page says what every live agent lacks
    /// for it (ADR-0036, D13; ADR-0071).
    fn live_runs(&self) -> Vec<Runs>;

    /// `bot`, if `agent`'s live stream holds it assigned: since when, and its
    /// latest report on that stream (never an earlier stream's).
    fn held(&self, agent: AgentId, bot: BotId) -> Option<HeldBot>;

    /// `bot`'s latest report kept in memory, from whichever stream sent it:
    /// with the stored state, what the reconciler restores the bot from.
    fn latest(&self, bot: BotId) -> Option<LatestReport>;

    /// Takes `bot`'s latest report out of memory: a Resume or a Reset that
    /// clears the bot's stored state does, inside its transaction, so no
    /// placement after its commit restores what it cleared (S48).
    fn take_latest(&self, bot: BotId) -> Option<LatestReport>;

    /// Puts `report` back as its bot's latest, unless a report came in
    /// meanwhile: the clear that took it didn't commit.
    fn put_back_latest(&self, report: LatestReport);

    /// Sends `command` for `bot` through generation `generation` of
    /// `agent`'s live stream, the one found holding it: checked and queued
    /// at once, and only while that stream lives, isn't ended and holds the
    /// bot assigned; never queued for later, so a command dies with its
    /// stream (S48, S49).
    ///
    /// # Errors
    /// [`CommandRefused`]: `NotConnected` for another, an ended or no
    /// stream; `NotHeld` when that stream doesn't hold the bot assigned.
    fn command(
        &self,
        agent: AgentId,
        generation: u64,
        bot: BotId,
        command: Lifecycle,
    ) -> Result<(), CommandRefused>;

    /// Sends a user's chat line `message` for `bot`, as request `request`,
    /// through generation `generation` of `agent`'s live stream, the one
    /// found holding it: checked and queued at once as
    /// [`LiveAgents::command`] is, and never queued for later, so a line dies
    /// with its stream (ADR-0019, S65; ADR-0020, S5).
    ///
    /// # Errors
    /// [`CommandRefused`], as [`LiveAgents::command`]'s.
    fn send_chat(
        &self,
        agent: AgentId,
        generation: u64,
        bot: BotId,
        request: ChatRequestId,
        message: &ChatMessage,
    ) -> Result<(), CommandRefused>;

    /// Sends `answer` through generation `generation` of `agent`'s live
    /// stream, the one that asked: checked and queued at once, only while
    /// that stream lives and isn't ended, and a grant only while it holds
    /// the bot assigned; never through another stream of the agent, whose
    /// request numbers start again at 1 (S57).
    ///
    /// # Errors
    /// [`AnswerRefused`]: `NotConnected` for another, an ended or no stream;
    /// `NotHeld` when a grant's stream doesn't hold the bot assigned.
    fn answer_session(
        &self,
        agent: AgentId,
        generation: u64,
        answer: SessionAnswer,
    ) -> Result<(), AnswerRefused>;

    /// Asks what `bot` sees through generation `generation` of `agent`'s
    /// live stream, the one found holding it (Plan.md P16.20): checked and
    /// queued at once, only while that stream lives, isn't ended, holds the
    /// bot assigned and runs script API level 2, and only while fewer than
    /// its bound of requests wait on it. Its answer comes only from that
    /// stream.
    ///
    /// # Errors
    /// [`ScreenRefused`].
    fn read_screen(
        &self,
        agent: AgentId,
        generation: u64,
        bot: BotId,
    ) -> Result<ScreenWait, ScreenRefused>;

    /// Where the live facts of each of `bots` come from: the live stream that
    /// holds it assigned, for each that has one that isn't ended (Plan.md
    /// P18.7).
    fn facts_sources(&self, bots: &[BotId]) -> HashMap<BotId, FactsSource>;

    /// Tells generation `generation` of `agent`'s live stream, the one found
    /// holding `bot`, which `parts` of the bot's live facts to send from now
    /// on (Plan.md P18.7; ADR-0063, F1, F7, F8). It replaces the stream's
    /// watch of that bot, and no part ends it. Checked and queued at once,
    /// only while that stream lives, isn't ended, holds the bot assigned and
    /// named a facts level in its hello; never queued for later.
    ///
    /// - **The first `BotFacts` after every watch, the same watch again
    ///   included, tells every watched part whole:** the vitals as they are;
    ///   the place; the inventory's held slot and all 41 slots, each as an
    ///   item, as empty or as not known. `forgotten` names a watched part
    ///   instead when nothing of it is known. It forgets nothing that it then
    ///   tells. It is sent even when nothing is known. One that is too heavy
    ///   is split as any other. A watch of no part is answered with nothing.
    /// - **`forgotten`, and a slot that isn't known, may come at any time and
    ///   more than once for one watch.** Each is taken as what it says, never
    ///   as the answer to the last watch.
    /// - **A watch ends** with its stream, with the bot's `Unassign`, and
    ///   with a watch of no part. It doesn't survive an `Unassign` followed
    ///   by an `Assign`: whoever keeps the watch sends it again.
    /// - **A watch for a bot the agent doesn't hold is ignored** there, and
    ///   never ends the stream: an `Unassign` can cross it.
    /// - **The server drops a `BotFacts` for a bot or a part it doesn't
    ///   watch, or from a stream that doesn't hold the bot assigned,** and
    ///   never ends the stream for it: one can be on its way when a watch
    ///   ends.
    /// - **The server itself forgets a bot's facts** when the stream that
    ///   sent them ends, when the bot is unassigned or placed elsewhere, and
    ///   when nobody watches the part any more.
    ///
    /// # Errors
    /// [`WatchRefused`].
    fn watch_facts(
        &self,
        agent: AgentId,
        generation: u64,
        bot: BotId,
        parts: LiveParts,
    ) -> Result<(), WatchRefused>;
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone as _;
    use fleet_core::mc::{DeviceId, LoginKey};
    use rstest::rstest;
    use secrecy::SecretString;
    use uuid::Uuid;

    use super::*;

    const TOKEN: &str = "token-in-debug";
    const NAME: &str = "HiddenName8";
    const PROFILE: Uuid = Uuid::from_u128(0x0123_4567_89ab_4def_8123_4567_89ab_cdef);

    fn online() -> SessionCredentials {
        SessionCredentials::Online {
            username: NAME.parse().unwrap(),
            uuid: PROFILE,
            access_token: SecretString::from(TOKEN),
            expires_at: Utc.with_ymd_and_hms(2027, 1, 15, 9, 0, 0).unwrap(),
        }
    }

    fn offline() -> SessionCredentials {
        SessionCredentials::Offline {
            username: NAME.parse().unwrap(),
        }
    }

    fn bedrock() -> BedrockLogin {
        BedrockLogin {
            token: TOKEN.parse().unwrap(),
            key: LoginKey::try_from([0x5A; LoginKey::LEN].as_slice()).unwrap(),
            device_id: DeviceId::try_from(PROFILE).unwrap(),
            gamertag: Some(NAME.parse().unwrap()),
            expires_at: Utc.with_ymd_and_hms(2027, 1, 15, 9, 0, 0).unwrap(),
        }
    }

    /// A grant prints its session's kind and expiry, never its name, its
    /// UUID or its device's (the threat model), like `MinecraftSession`.
    #[rstest]
    #[case::online(online(), "Grant(Online { expires_at: 2027-01-15T09:00:00Z, .. })")]
    #[case::offline(offline(), "Grant(Offline { .. })")]
    #[case::bedrock(bedrock(), "Grant(Bedrock { expires_at: 2027-01-15T09:00:00Z, .. })")]
    fn a_session_answer_shows_its_grants_kind_and_expiry_never_the_name_or_the_uuid(
        #[case] credentials: impl Into<GrantedSession>,
        #[case] shown: &str,
    ) {
        let outcome = SessionOutcome::Grant(credentials.into());
        let answer = SessionAnswer {
            number: NonZeroU64::MIN,
            bot: BotId::new_v7(Utc.with_ymd_and_hms(2027, 1, 15, 8, 0, 0).unwrap(), [1; 10])
                .unwrap(),
            outcome: outcome.clone(),
        };

        for output in [
            format!("{outcome:?}"),
            format!("{outcome:#?}"),
            format!("{answer:?}"),
            format!("{answer:#?}"),
        ] {
            for secret in [
                TOKEN.to_owned(),
                NAME.to_owned(),
                PROFILE.hyphenated().to_string(),
                PROFILE.simple().to_string(),
            ] {
                assert!(!output.contains(&secret), "{output}");
            }
        }
        assert_eq!(format!("{outcome:?}"), shown);
    }
}
