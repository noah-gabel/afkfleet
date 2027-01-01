//! Rate limits (Plan.md P7.10, §7.4, ADR-0016): §7.4's request limits, each
//! a keyed governor limiter on an injected clock.
//!
//! - **Every request spends its client's per-IP limit**, in the
//!   middleware stack, before the timeout, the body or the router, so a 404
//!   scan and the health checks count too. The layer resolves the client's
//!   address once ([`client_ip`]) and puts it into the request as
//!   [`ClientIp`] ([`RateLimits::check_ip`]).
//! - **A route spends its class's limit** ([`RateClass`]): the login routes
//!   share one per-IP bucket, refresh and register have their own, and
//!   `Standard`, `Watch` and `LiveView` spend nothing more per IP. It's a route layer, so a
//!   404 or 405 spends no class token ([`RateLimits::check_class`]).
//! - **Every authed request spends its user's limit,** in `AuthUser`, right
//!   after authentication ([`RateLimits::check_user`]). On a route of the
//!   class `Watch` it then spends the user's own limit of watches of the
//!   bots' live facts too ([`RateLimits::check_facts_watch`],
//!   [`RateLimits::check_authed`]; Plan.md P18.7; ADR-0063, F6). How many of
//!   a user's sessions watch at once is `app::live_facts`'s to bound; what it
//!   refuses counts here ([`RateLimits::facts_session_refused`]). On one of the
//!   class `LiveView` it spends the user's own limit of tickets for a live view
//!   ([`RateLimits::check_live_view`]; P18.9; ADR-0081, W4).
//! - **Creating a grant by a username spends its own per-user limit** too,
//!   in its handler, since each one tries a name
//!   ([`RateLimits::check_grant_by_name`]; ADR-0018, group E).
//! - **Reading the suggestions behind "Share with" spends its own per-user
//!   limit,** one bucket across all of the user's accounts, in its handler
//!   after `authorize()` and the pending check, since a walk of the names
//!   costs one read per character ([`RateLimits::check_grant_candidates`];
//!   ADR-0020, S127).
//! - **A look at what a bot sees spends its user's own limit,** in its
//!   handler after `authorize()`, since each one asks the bot's agent
//!   ([`RateLimits::check_screen_read`]; Plan.md P16.20).
//! - **An `Enroll` call on the gRPC port spends its client's own per-IP
//!   limit,** in that port's interceptor before the request is read
//!   ([`RateLimits::check_enroll`]; ADR-0019, S14).
//! - **A `Connect` call spends its client certificate's limit,** in that
//!   port's other interceptor, right after the certificate check and before
//!   any parse or read ([`RateLimits::check_connect`]; ADR-0019, S30).
//! - **A bot action that makes its account join a server spends the bot's
//!   limit** (start, restart, reset, resume, a new server address), in its
//!   handler right after `authorize()`, so it never tells a stranger the bot
//!   exists; stopping never spends it ([`RateLimits::check_bot_action`];
//!   ADR-0019, S52).
//! - **A chat line sent through the API spends its user's chat limit, then
//!   its bot's**, in its handler right after `authorize()` and the pointer
//!   to `/command`, whatever then happens to it, so neither tells a stranger
//!   the bot exists ([`RateLimits::check_chat_user`],
//!   [`RateLimits::check_chat_bot`]; ADR-0020, S3). The bot's is the chat
//!   rate its agent enforces too, sent in its spec.
//! - **A live events socket takes one of its user's places** before the
//!   upgrade, given back when the socket ends however it ends
//!   ([`RateLimits::open_socket`]; ADR-0020, S35): a cap, not a rate.
//! - **A fresh session request on the gRPC port spends its bot's limit**,
//!   in its stream's session, once the registry found the stream holding the
//!   bot assigned, and before the request is queued: each fresh session the
//!   server mints costs a Microsoft refresh
//!   ([`RateLimits::check_fresh_session`]; ADR-0019, S58).
//! - **Keys:** an IPv4 client by its address, an IPv6 client by its /64
//!   ([`limiter_key`]); a user by their ID; a client certificate by its
//!   fingerprint; a bot by its ID.
//! - **A refusal** is `ApiError::RateLimited` with governor's wait, which
//!   the error model sends as `Retry-After` in whole seconds, rounded up.
//!   The trace layer logs a refused request's line at `debug`, and each
//!   limit counts its refusals ([`RateLimits::take_refusals`]) for the
//!   server's periodic summary, so a flood doesn't flood the log.
//!   Each refusal also counts in the server's metrics under its limit, as it
//!   happens ([`RateLimits::with_metrics`]; P12.4).
//! - **The clock** is the server's `Clock` port ([`LimiterClock`]): in
//!   production a monotonic one, so a step of the wall clock can't refuse
//!   every client, and in tests the `ManualClock` everything else uses.
//! - **Memory:** a limiter keeps one entry per key it has seen;
//!   [`RateLimits::retain_recent`], run periodically by the server, drops
//!   every entry whose bucket has been full again for one interval.

mod client_ip;
mod net;
mod sockets;

use core::fmt;
use core::num::NonZeroU32;
use core::sync::atomic::{AtomicU64, Ordering};
use core::time::Duration;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::extract::{ConnectInfo, FromRequestParts as _, Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse as _, Response};
use chrono::{DateTime, Utc};
use fleet_core::id::{BotId, UserId};
use fleet_core::pki::CertFingerprint;
use fleet_core::system::Clock;
use fleet_core::time::elapsed;
use governor::middleware::NoOpMiddleware;
use governor::nanos::Nanos;
use governor::state::keyed::HashMapStateStore;
use governor::{Quota, RateLimiter};

pub use client_ip::{ClientIp, MissingClientIp, MissingPeerAddress, X_FORWARDED_FOR, client_ip};
pub use net::{IpNet, IpNetError, TrustedProxies, limiter_key};
pub use sockets::SocketSlot;
use sockets::SocketSlots;

use super::error::ApiError;
use super::routes::RateClass;
use crate::config::{Rate, RateLimitConfig};
use crate::metrics::{Limit, ServerMetrics};

/// governor's clock over the server's [`Clock`] port: the time since its
/// first reading. A reading before that (a clock that went back) counts as
/// that first reading, so it never panics; production passes a monotonic
/// clock, which never goes back.
#[derive(Clone)]
pub struct LimiterClock {
    clock: Arc<dyn Clock>,
    start: DateTime<Utc>,
}

impl LimiterClock {
    /// A clock that reads `clock`, starting now.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        let start = clock.now();
        Self { clock, start }
    }
}

impl fmt::Debug for LimiterClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LimiterClock")
            .field("start", &self.start)
            .finish_non_exhaustive()
    }
}

impl governor::clock::Clock for LimiterClock {
    type Instant = Nanos;

    fn now(&self) -> Nanos {
        Nanos::from(elapsed(self.start, self.clock.now()))
    }
}

/// A keyed limiter on the [`LimiterClock`].
type Limiter<K> = RateLimiter<K, HashMapStateStore<K>, LimiterClock, NoOpMiddleware<Nanos>>;

/// A refused request: when its client may try again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused {
    /// The limiter's wait until one more request is allowed.
    pub retry_after: Duration,
}

/// `rate_limited`, with the wait as `Retry-After`.
impl From<Refused> for ApiError {
    fn from(refused: Refused) -> Self {
        Self::RateLimited {
            retry_after: refused.retry_after,
        }
    }
}

/// A user who holds as many live events sockets open as
/// `ws_connections_per_user` allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the user holds as many live events sockets open as allowed")]
pub struct SocketsFull;

/// `too_many_connections`, with `Retry-After` the idle timeout's: the
/// longest one of the user's dead sockets can hold its place.
impl From<SocketsFull> for ApiError {
    fn from(SocketsFull: SocketsFull) -> Self {
        Self::TooManyConnections {
            retry_after: crate::http::ws::IDLE_TIMEOUT,
        }
    }
}

/// How many requests each limit refused since the last
/// [`RateLimits::take_refusals`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Refusals {
    /// The global per-IP limit.
    pub per_ip: u64,
    /// The login routes' shared per-IP limit.
    pub login: u64,
    /// The refresh route's per-IP limit.
    pub refresh: u64,
    /// The register route's per-IP limit.
    pub register: u64,
    /// The per-user limit of authed requests.
    pub per_user: u64,
    /// The per-user limit of grants created by a username.
    pub grants_by_name: u64,
    /// The per-user limit of reads of the suggestions behind "Share with".
    pub grant_candidates: u64,
    /// The per-user limit of looks at what a bot sees.
    pub screen_reads: u64,
    /// The per-user limit of watches of the bots' live facts.
    pub facts_watches: u64,
    /// The most sessions of one user that watch live facts at once.
    pub facts_sessions: u64,
    /// The per-user limit of tickets for a bot's live view.
    pub live_views: u64,
    /// The per-IP limit of `Enroll` calls on the gRPC port.
    pub enroll: u64,
    /// The per-certificate limit of `Connect` calls on the gRPC port.
    pub connect: u64,
    /// The per-bot limit of actions that make its account join a server.
    pub bot_actions: u64,
    /// The per-bot limit of fresh session requests on the gRPC port.
    pub fresh_sessions: u64,
    /// The per-user limit of chat lines sent through the API.
    pub chat_per_user: u64,
    /// The per-bot limit of chat lines sent through the API.
    pub chat_per_bot: u64,
    /// The per-user cap on open live events sockets.
    pub ws_connections: u64,
}

impl Refusals {
    /// Whether no limit refused anything.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.per_ip == 0
            && self.login == 0
            && self.refresh == 0
            && self.register == 0
            && self.per_user == 0
            && self.grants_by_name == 0
            && self.grant_candidates == 0
            && self.screen_reads == 0
            && self.facts_watches == 0
            && self.facts_sessions == 0
            && self.live_views == 0
            && self.enroll == 0
            && self.connect == 0
            && self.bot_actions == 0
            && self.fresh_sessions == 0
            && self.chat_per_user == 0
            && self.chat_per_bot == 0
            && self.ws_connections == 0
    }
}

/// The refusal counters, one per limit.
#[derive(Debug, Default)]
struct Counters {
    per_ip: AtomicU64,
    login: AtomicU64,
    refresh: AtomicU64,
    register: AtomicU64,
    per_user: AtomicU64,
    grants_by_name: AtomicU64,
    grant_candidates: AtomicU64,
    screen_reads: AtomicU64,
    facts_watches: AtomicU64,
    facts_sessions: AtomicU64,
    live_views: AtomicU64,
    enroll: AtomicU64,
    connect: AtomicU64,
    bot_actions: AtomicU64,
    fresh_sessions: AtomicU64,
    chat_per_user: AtomicU64,
    chat_per_bot: AtomicU64,
    ws_connections: AtomicU64,
}

/// Every limiter, built from `[rate_limits]`.
struct Limiters {
    clock: LimiterClock,
    per_ip: Limiter<IpAddr>,
    login: Limiter<IpAddr>,
    refresh: Limiter<IpAddr>,
    register: Limiter<IpAddr>,
    per_user: Limiter<UserId>,
    grants_by_name: Limiter<UserId>,
    grant_candidates: Limiter<UserId>,
    screen_reads: Limiter<UserId>,
    facts_watches: Limiter<UserId>,
    live_views: Limiter<UserId>,
    enroll: Limiter<IpAddr>,
    connect: Limiter<CertFingerprint>,
    bot_actions: Limiter<BotId>,
    fresh_sessions: Limiter<BotId>,
    chat_per_user: Limiter<UserId>,
    chat_per_bot: Limiter<BotId>,
    /// How long a bot's chat bucket takes to hold one more line.
    chat_interval: Duration,
    /// The live events sockets' places, per user.
    sockets: SocketSlots,
    refused: Counters,
}

/// §7.4's request limits; clones share them, and the metrics their
/// refusals count in (P12.4). See the [module docs](self).
#[derive(Clone)]
pub struct RateLimits(Arc<Limiters>, ServerMetrics);

impl fmt::Debug for RateLimits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RateLimits")
            .field("clock", &self.0.clock)
            .field("tracked", &self.tracked())
            .finish_non_exhaustive()
    }
}

/// The limiter for `rate`. A zero interval can't come from the config's
/// ranges; it would allow everything at once instead of panicking.
fn limiter<K: core::hash::Hash + Eq + Clone>(rate: Rate, clock: &LimiterClock) -> Limiter<K> {
    let quota = Quota::with_period(rate.interval())
        .unwrap_or_else(|| Quota::per_second(NonZeroU32::MAX))
        .allow_burst(rate.burst());
    RateLimiter::hashmap_with_clock(quota, clock.clone())
}

impl RateLimits {
    /// The limits of `config`, on `clock`.
    #[must_use]
    pub fn new(config: &RateLimitConfig, clock: Arc<dyn Clock>) -> Self {
        let clock = LimiterClock::new(clock);
        Self(
            Arc::new(Limiters {
                per_ip: limiter(config.per_ip, &clock),
                login: limiter(config.login, &clock),
                refresh: limiter(config.refresh, &clock),
                register: limiter(config.register, &clock),
                per_user: limiter(config.per_user, &clock),
                grants_by_name: limiter(config.grants_by_name, &clock),
                grant_candidates: limiter(config.grant_candidates, &clock),
                screen_reads: limiter(config.screen_reads, &clock),
                facts_watches: limiter(config.facts_watches, &clock),
                live_views: limiter(config.live_views, &clock),
                enroll: limiter(config.enroll, &clock),
                connect: limiter(config.connect, &clock),
                bot_actions: limiter(config.bot_actions, &clock),
                fresh_sessions: limiter(config.fresh_sessions, &clock),
                chat_per_user: limiter(config.chat_per_user, &clock),
                chat_per_bot: limiter(Rate::from(config.chat_per_bot), &clock),
                chat_interval: config.chat_per_bot.interval(),
                sockets: SocketSlots::new(config.ws_connections_per_user),
                refused: Counters::default(),
                clock,
            }),
            ServerMetrics::off(),
        )
    }

    /// The same limits, each refusal also counted in `metrics` under its
    /// limit, as it happens (P12.4; ADR-0022, S11).
    #[must_use]
    pub fn with_metrics(self, metrics: ServerMetrics) -> Self {
        Self(self.0, metrics)
    }

    /// `spent`, a refusal counted under `limit` too.
    fn counted(&self, limit: Limit, spent: Result<(), Refused>) -> Result<(), Refused> {
        if spent.is_err() {
            self.1.rate_limit_refused(limit);
        }
        spent
    }

    /// Spends one of `ip`'s global per-IP requests.
    ///
    /// # Errors
    /// [`Refused`] when its bucket is empty.
    pub fn check_ip(&self, ip: IpAddr) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::PerIp,
            spend(
                &limits.per_ip,
                &limits.clock,
                &limiter_key(ip),
                &limits.refused.per_ip,
            ),
        )
    }

    /// Spends one of `ip`'s requests of `class`; `Standard` spends nothing,
    /// and `Watch` and `LiveView` spend their user's
    /// ([`check_authed`](Self::check_authed)).
    ///
    /// # Errors
    /// [`Refused`] when its bucket is empty.
    pub fn check_class(&self, class: RateClass, ip: IpAddr) -> Result<(), Refused> {
        let limits = &self.0;
        let (limiter, refused, limit) = match class {
            RateClass::Standard | RateClass::Watch | RateClass::LiveView => return Ok(()),
            RateClass::Login => (&limits.login, &limits.refused.login, Limit::Login),
            RateClass::Refresh => (&limits.refresh, &limits.refused.refresh, Limit::Refresh),
            RateClass::Register => (&limits.register, &limits.refused.register, Limit::Register),
        };
        self.counted(
            limit,
            spend(limiter, &limits.clock, &limiter_key(ip), refused),
        )
    }

    /// Spends one of `user`'s grants created by a username, which the grant
    /// handler does first: each one tries a name
    /// (ADR-0018, group E).
    ///
    /// # Errors
    /// [`Refused`] when their bucket is empty.
    pub fn check_grant_by_name(&self, user: UserId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::GrantsByName,
            spend(
                &limits.grants_by_name,
                &limits.clock,
                &user,
                &limits.refused.grants_by_name,
            ),
        )
    }

    /// Spends one of `user`'s reads of the suggestions behind "Share with",
    /// after they're authorized, so a call refused before it spends nothing
    /// (ADR-0020, S127).
    ///
    /// # Errors
    /// [`Refused`] when their bucket is empty.
    pub fn check_grant_candidates(&self, user: UserId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::GrantCandidates,
            spend(
                &limits.grant_candidates,
                &limits.clock,
                &user,
                &limits.refused.grant_candidates,
            ),
        )
    }

    /// Spends one of `user`'s looks at what a bot sees, after they're
    /// authorized to see the bot, so a look at a bot they may not see
    /// spends nothing and tells them nothing (Plan.md P16.20).
    ///
    /// # Errors
    /// [`Refused`] when their bucket is empty.
    pub fn check_screen_read(&self, user: UserId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::ScreenReads,
            spend(
                &limits.screen_reads,
                &limits.clock,
                &user,
                &limits.refused.screen_reads,
            ),
        )
    }

    /// Spends one of `user`'s requests to a route of `class`, which
    /// `AuthUser` does once it knows them: one of all their requests, and on a
    /// [`RateClass::Watch`] route then one of their watches too (Plan.md
    /// P18.7; ADR-0063, F6), on a [`RateClass::LiveView`] one a ticket for a
    /// live view. A request the first limit refuses spends nothing of the
    /// second.
    ///
    /// # Errors
    /// [`Refused`] when one of the buckets is empty.
    pub fn check_authed(&self, class: RateClass, user: UserId) -> Result<(), Refused> {
        self.check_user(user)?;
        match class {
            RateClass::Watch => self.check_facts_watch(user),
            RateClass::LiveView => self.check_live_view(user),
            RateClass::Standard | RateClass::Login | RateClass::Refresh | RateClass::Register => {
                Ok(())
            }
        }
    }

    /// Spends one of `user`'s watches of the bots' live facts, sent or
    /// renewed (Plan.md P18.7).
    ///
    /// # Errors
    /// [`Refused`] when their bucket is empty.
    pub fn check_facts_watch(&self, user: UserId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::FactsWatches,
            spend(
                &limits.facts_watches,
                &limits.clock,
                &user,
                &limits.refused.facts_watches,
            ),
        )
    }

    /// Spends one of `user`'s tickets for a bot's live view (Plan.md P18.9).
    ///
    /// # Errors
    /// [`Refused`] when their bucket is empty.
    pub fn check_live_view(&self, user: UserId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::LiveViews,
            spend(
                &limits.live_views,
                &limits.clock,
                &user,
                &limits.refused.live_views,
            ),
        )
    }

    /// Counts a watch refused because its user has as many sessions that
    /// watch as they may ([`LEASES_PER_USER`]).
    ///
    /// [`LEASES_PER_USER`]: crate::app::live_facts::LEASES_PER_USER
    pub fn facts_session_refused(&self) {
        self.0
            .refused
            .facts_sessions
            .fetch_add(1, Ordering::Relaxed);
        self.1.rate_limit_refused(Limit::FactsSessions);
    }

    /// Spends one of `ip`'s `Enroll` calls, which the gRPC port's
    /// interceptor does before the request is read (ADR-0019, S14).
    ///
    /// # Errors
    /// [`Refused`] when its bucket is empty.
    pub fn check_enroll(&self, ip: IpAddr) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::Enroll,
            spend(
                &limits.enroll,
                &limits.clock,
                &limiter_key(ip),
                &limits.refused.enroll,
            ),
        )
    }

    /// Spends one of the `Connect` calls of the client certificate whose
    /// fingerprint is `certificate`, which the gRPC port's gate does before
    /// any parse or read (ADR-0019, S30).
    ///
    /// # Errors
    /// [`Refused`] when its bucket is empty.
    pub fn check_connect(&self, certificate: CertFingerprint) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::Connect,
            spend(
                &limits.connect,
                &limits.clock,
                &certificate,
                &limits.refused.connect,
            ),
        )
    }

    /// Spends one of `bot`'s actions that make its account join a server,
    /// which its handler does right after `authorize()` (ADR-0019, S52).
    ///
    /// # Errors
    /// [`Refused`] when its bucket is empty.
    pub fn check_bot_action(&self, bot: BotId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::BotActions,
            spend(
                &limits.bot_actions,
                &limits.clock,
                &bot,
                &limits.refused.bot_actions,
            ),
        )
    }

    /// Spends one of `bot`'s fresh session requests, which a `Connect`
    /// stream does once it found itself holding the bot assigned, before
    /// the request is queued (ADR-0019, S58).
    ///
    /// # Errors
    /// [`Refused`] when its bucket is empty.
    pub fn check_fresh_session(&self, bot: BotId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::FreshSessions,
            spend(
                &limits.fresh_sessions,
                &limits.clock,
                &bot,
                &limits.refused.fresh_sessions,
            ),
        )
    }

    /// Spends one of `user`'s chat lines, which a chat route does right
    /// after `authorize()` (ADR-0020, S3).
    ///
    /// # Errors
    /// [`Refused`] when their bucket is empty.
    pub fn check_chat_user(&self, user: UserId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::ChatPerUser,
            spend(
                &limits.chat_per_user,
                &limits.clock,
                &user,
                &limits.refused.chat_per_user,
            ),
        )
    }

    /// Spends one of `bot`'s chat lines, after its sender's
    /// ([`RateLimits::check_chat_user`]): the chat rate the bot's agent
    /// enforces too (ADR-0020, S3).
    ///
    /// # Errors
    /// [`Refused`] when its bucket is empty.
    pub fn check_chat_bot(&self, bot: BotId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::ChatPerBot,
            spend(
                &limits.chat_per_bot,
                &limits.clock,
                &bot,
                &limits.refused.chat_per_bot,
            ),
        )
    }

    /// How long a bot's chat bucket takes to hold one more line: what a 429
    /// says when the bot's agent refused a line for its rate (ADR-0020, S5).
    #[must_use]
    pub fn chat_retry_after(&self) -> Duration {
        self.0.chat_interval
    }

    /// Spends one of `user`'s authed requests.
    ///
    /// # Errors
    /// [`Refused`] when their bucket is empty.
    pub fn check_user(&self, user: UserId) -> Result<(), Refused> {
        let limits = &self.0;
        self.counted(
            Limit::PerUser,
            spend(
                &limits.per_user,
                &limits.clock,
                &user,
                &limits.refused.per_user,
            ),
        )
    }

    /// Drops every key whose bucket has been full again for one interval:
    /// governor keeps one entry per key it has seen until then.
    pub fn retain_recent(&self) {
        let limits = &self.0;
        limits.per_ip.retain_recent();
        limits.login.retain_recent();
        limits.refresh.retain_recent();
        limits.register.retain_recent();
        limits.per_user.retain_recent();
        limits.grants_by_name.retain_recent();
        limits.grant_candidates.retain_recent();
        limits.screen_reads.retain_recent();
        limits.facts_watches.retain_recent();
        limits.live_views.retain_recent();
        limits.enroll.retain_recent();
        limits.connect.retain_recent();
        limits.bot_actions.retain_recent();
        limits.fresh_sessions.retain_recent();
        limits.chat_per_user.retain_recent();
        limits.chat_per_bot.retain_recent();
    }

    /// Takes one of `user`'s places for a live events socket, which its
    /// connect does right before the upgrade; the socket holds it until it
    /// ends (ADR-0020, S35).
    ///
    /// # Errors
    /// [`SocketsFull`] when they hold as many as `ws_connections_per_user`
    /// allows; counted for the summary.
    pub fn open_socket(&self, user: UserId) -> Result<SocketSlot, SocketsFull> {
        let limits = &self.0;
        limits.sockets.take(user).ok_or_else(|| {
            limits
                .refused
                .ws_connections
                .fetch_add(1, Ordering::Relaxed);
            self.1.rate_limit_refused(Limit::WsConnections);
            SocketsFull
        })
    }

    /// How many live events sockets hold a place, everyone's together.
    #[must_use]
    pub fn open_sockets(&self) -> u64 {
        self.0.sockets.open()
    }

    /// How many keys the limiters hold.
    #[must_use]
    pub fn tracked(&self) -> usize {
        let limits = &self.0;
        limits.per_ip.len()
            + limits.login.len()
            + limits.refresh.len()
            + limits.register.len()
            + limits.per_user.len()
            + limits.grants_by_name.len()
            + limits.grant_candidates.len()
            + limits.screen_reads.len()
            + limits.facts_watches.len()
            + limits.live_views.len()
            + limits.enroll.len()
            + limits.connect.len()
            + limits.bot_actions.len()
            + limits.fresh_sessions.len()
            + limits.chat_per_user.len()
            + limits.chat_per_bot.len()
    }

    /// The refusals since the last call, and starts counting again.
    #[must_use]
    pub fn take_refusals(&self) -> Refusals {
        let refused = &self.0.refused;
        let take = |counter: &AtomicU64| counter.swap(0, Ordering::Relaxed);
        Refusals {
            per_ip: take(&refused.per_ip),
            login: take(&refused.login),
            refresh: take(&refused.refresh),
            register: take(&refused.register),
            per_user: take(&refused.per_user),
            grants_by_name: take(&refused.grants_by_name),
            grant_candidates: take(&refused.grant_candidates),
            screen_reads: take(&refused.screen_reads),
            facts_watches: take(&refused.facts_watches),
            live_views: take(&refused.live_views),
            facts_sessions: take(&refused.facts_sessions),
            enroll: take(&refused.enroll),
            connect: take(&refused.connect),
            bot_actions: take(&refused.bot_actions),
            fresh_sessions: take(&refused.fresh_sessions),
            chat_per_user: take(&refused.chat_per_user),
            chat_per_bot: take(&refused.chat_per_bot),
            ws_connections: take(&refused.ws_connections),
        }
    }
}

/// What the stack's per-IP layer needs: the trusted proxies and the limits.
#[derive(Debug, Clone)]
pub(crate) struct PerIpLayer {
    proxies: Arc<TrustedProxies>,
    limits: RateLimits,
}

impl PerIpLayer {
    /// The layer's state over `proxies` and `limits`.
    pub(crate) fn new(proxies: &TrustedProxies, limits: RateLimits) -> Self {
        Self {
            proxies: Arc::new(proxies.clone()),
            limits,
        }
    }
}

/// The stack's per-IP layer: resolves the client's address, puts it into
/// the request as [`ClientIp`] and spends one of its per-IP requests. The
/// peer comes from axum's `ConnectInfo` extractor (which a test's
/// `MockConnectInfo` feeds too); a request without it is a wiring bug: an
/// internal error.
pub(crate) async fn per_ip(
    State(layer): State<PerIpLayer>,
    request: Request,
    next: Next,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let Ok(ConnectInfo(peer)) =
        ConnectInfo::<SocketAddr>::from_request_parts(&mut parts, &()).await
    else {
        return ApiError::internal(MissingPeerAddress).into_response();
    };
    let client = client_ip(peer.ip(), &parts.headers, &layer.proxies);
    parts.extensions.insert(ClientIp(client));
    let request = Request::from_parts(parts, body);
    if let Err(refused) = layer.limits.check_ip(client) {
        return ApiError::from(refused).into_response();
    }
    next.run(request).await
}

/// What a route's class layer needs.
#[derive(Debug, Clone)]
pub(crate) struct ClassLayer {
    class: RateClass,
    limits: RateLimits,
}

impl ClassLayer {
    /// The layer's state for `class` over `limits`.
    pub(crate) const fn new(class: RateClass, limits: RateLimits) -> Self {
        Self { class, limits }
    }
}

/// A route's class layer: spends one of the client's requests of the
/// route's class, and leaves the class in the request's extensions. The client's address comes from the stack's per-IP
/// layer; without it, the route was served outside the stack, a wiring bug.
pub(crate) async fn per_class(
    State(layer): State<ClassLayer>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(ClientIp(client)) = request.extensions().get::<ClientIp>().copied() else {
        return ApiError::internal(MissingClientIp).into_response();
    };
    if let Err(refused) = layer.limits.check_class(layer.class, client) {
        return ApiError::from(refused).into_response();
    }
    // For the limits spent once the user is known ([`RateLimits::check_authed`]).
    request.extensions_mut().insert(layer.class);
    next.run(request).await
}

/// Takes one key's request from `limiter`, counting a refusal in `refused`.
fn spend<K: core::hash::Hash + Eq + Clone>(
    limiter: &Limiter<K>,
    clock: &LimiterClock,
    key: &K,
    refused: &AtomicU64,
) -> Result<(), Refused> {
    use governor::clock::Clock as _;

    limiter.check_key(key).map_err(|not_until| {
        refused.fetch_add(1, Ordering::Relaxed);
        Refused {
            retry_after: not_until.wait_time_from(clock.now()),
        }
    })
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone as _;
    use fleet_testkit::system::ManualClock;
    use governor::clock::Clock as _;

    use super::*;
    use crate::config::LinkFlowLimits;

    fn start() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2027, 1, 15, 8, 0, 0).unwrap()
    }

    fn nonzero(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).unwrap()
    }

    /// Two requests a second with a burst of 2 for every limit.
    fn tight() -> RateLimitConfig {
        let rate = Rate::per_second(nonzero(2), nonzero(2));
        RateLimitConfig {
            per_ip: rate,
            login: rate,
            refresh: rate,
            register: rate,
            per_user: rate,
            link_flows: LinkFlowLimits::default(),
            grants_by_name: rate,
            grant_candidates: rate,
            screen_reads: rate,
            facts_watches: rate,
            live_views: rate,
            enroll: rate,
            connect: rate,
            bot_actions: rate,
            fresh_sessions: rate,
            chat_per_bot: fleet_core::chat::ChatRate::default(),
            chat_per_user: rate,
            ws_connections_per_user: nonzero(2),
        }
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn user(n: u8) -> UserId {
        UserId::new_v7(start(), [n; 10]).unwrap()
    }

    #[test]
    fn the_limiter_clock_measures_from_its_first_reading() {
        let clock = ManualClock::new(start());
        let limiter = LimiterClock::new(Arc::new(clock.clone()));

        clock.advance(Duration::from_millis(1500));

        assert_eq!(Duration::from(limiter.now()), Duration::from_millis(1500));
    }

    #[test]
    fn a_clock_that_went_back_reads_as_the_first_reading() {
        let clock = ManualClock::new(start());
        let limiter = LimiterClock::new(Arc::new(clock.clone()));

        clock.set(start() - chrono::TimeDelta::seconds(30));

        assert_eq!(Duration::from(limiter.now()), Duration::ZERO);
    }

    #[test]
    fn a_refusal_is_rate_limited_with_its_wait() {
        let error = ApiError::from(Refused {
            retry_after: Duration::from_millis(1200),
        });

        assert!(matches!(
            error,
            ApiError::RateLimited { retry_after } if retry_after == Duration::from_millis(1200)
        ));
    }

    #[test]
    fn a_burst_is_allowed_then_refused_with_the_wait_until_the_next_request() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));

        assert_eq!(limits.check_ip(ip("192.0.2.10")), Ok(()));
        assert_eq!(limits.check_ip(ip("192.0.2.10")), Ok(()));
        assert_eq!(
            limits.check_ip(ip("192.0.2.10")),
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_ip(ip("192.0.2.10")), Ok(()));
    }

    #[test]
    fn each_limit_has_its_own_buckets() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));
        for _ in 0..2 {
            limits.check_ip(ip("192.0.2.10")).unwrap();
        }

        assert!(limits.check_ip(ip("192.0.2.10")).is_err());
        assert_eq!(limits.check_ip(ip("198.51.100.10")), Ok(()));
        for class in [RateClass::Login, RateClass::Refresh, RateClass::Register] {
            assert_eq!(
                limits.check_class(class, ip("192.0.2.10")),
                Ok(()),
                "{class:?}"
            );
        }
        assert_eq!(limits.check_user(user(1)), Ok(()));
        assert_eq!(limits.check_grant_by_name(user(1)), Ok(()));
        assert_eq!(limits.check_enroll(ip("192.0.2.10")), Ok(()));
    }

    #[test]
    fn grants_by_name_are_refused_past_their_burst_apart_from_other_requests() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        for _ in 0..2 {
            limits.check_grant_by_name(user(1)).unwrap();
        }

        assert_eq!(
            limits.check_grant_by_name(user(1)),
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        assert_eq!(limits.check_grant_by_name(user(2)), Ok(()));
        assert_eq!(limits.check_user(user(1)), Ok(()));
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_grant_by_name(user(1)), Ok(()));
    }

    #[test]
    fn watches_of_live_facts_have_a_users_limit_of_their_own() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        for _ in 0..2 {
            limits.check_facts_watch(user(1)).unwrap();
        }

        let refused = limits.check_facts_watch(user(1));

        assert_eq!(
            refused,
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        assert_eq!(limits.check_facts_watch(user(2)), Ok(()));
        assert_eq!(limits.check_user(user(1)), Ok(()));
        assert_eq!(limits.check_screen_read(user(1)), Ok(()));
        assert_eq!(limits.take_refusals().facts_watches, 1);
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_facts_watch(user(1)), Ok(()));
    }

    /// A watch is one of its user's requests like any other, and one of
    /// their watches besides: the general limit first, so a watch it refuses
    /// spends none of the other.
    #[test]
    fn a_watch_spends_its_users_general_limit_and_then_the_watches_own() {
        let count = |n| NonZeroU32::new(n).unwrap();
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(
            &RateLimitConfig {
                per_user: Rate::per_minute(count(3)),
                facts_watches: Rate::per_minute(count(2)),
                ..tight()
            },
            Arc::new(clock.clone()),
        );
        let watch = |of| limits.check_authed(RateClass::Watch, user(of)).is_ok();
        let request = |of| limits.check_authed(RateClass::Standard, user(of)).is_ok();
        let refused = || {
            let refused = limits.take_refusals();
            (refused.per_user, refused.facts_watches)
        };

        let watches = [watch(1), watch(1), watch(1)];
        let by_the_watches = refused();
        let request_after = request(1);
        let by_the_general = refused();
        let requests = [request(2), request(2), request(2), watch(2)];
        let general_first = refused();
        let watches_left = limits.0.facts_watches.len();

        assert_eq!(watches, [true, true, false]);
        assert_eq!(by_the_watches, (0, 1));
        assert!(
            !request_after,
            "the watches spent nothing of the general one"
        );
        assert_eq!(by_the_general, (1, 0));
        assert_eq!(requests, [true, true, true, false]);
        assert_eq!(general_first, (1, 0));
        assert_eq!(watches_left, 1, "user 2's refused watch spent one");
    }

    #[test]
    fn screen_reads_are_refused_past_their_burst_apart_from_other_users() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));
        for _ in 0..2 {
            limits.check_screen_read(user(1)).unwrap();
        }

        let refused = limits.check_screen_read(user(1));

        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(limits.check_screen_read(user(2)), Ok(()));
        assert_eq!(limits.check_grant_candidates(user(1)), Ok(()));
        assert_eq!(limits.take_refusals().screen_reads, 1);
    }

    #[test]
    fn grant_candidates_are_refused_past_their_burst_apart_from_other_requests() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        for _ in 0..2 {
            limits.check_grant_candidates(user(1)).unwrap();
        }

        assert_eq!(
            limits.check_grant_candidates(user(1)),
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        assert_eq!(limits.check_grant_candidates(user(2)), Ok(()));
        assert_eq!(limits.check_grant_by_name(user(1)), Ok(()));
        assert_eq!(limits.take_refusals().grant_candidates, 1);
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_grant_candidates(user(1)), Ok(()));
    }

    #[test]
    fn enrollments_are_refused_past_their_burst_per_client_apart_from_other_requests() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        limits.check_enroll(ip("2001:db8:0:1::1")).unwrap();
        limits.check_enroll(ip("2001:db8:0:1::2")).unwrap();

        assert_eq!(
            limits.check_enroll(ip("2001:db8:0:1:ffff::9")),
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        assert_eq!(limits.check_enroll(ip("2001:db8:0:2::1")), Ok(()));
        assert_eq!(limits.check_ip(ip("2001:db8:0:1::1")), Ok(()));
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_enroll(ip("2001:db8:0:1::1")), Ok(()));
    }

    fn fingerprint(n: u8) -> CertFingerprint {
        CertFingerprint::from_digest([n; 32])
    }

    #[test]
    fn connects_are_refused_past_their_burst_per_certificate_apart_from_other_requests() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        limits.check_connect(fingerprint(1)).unwrap();
        limits.check_connect(fingerprint(1)).unwrap();

        assert_eq!(
            limits.check_connect(fingerprint(1)),
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        assert_eq!(limits.check_connect(fingerprint(2)), Ok(()));
        assert_eq!(limits.check_enroll(ip("192.0.2.10")), Ok(()));
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_connect(fingerprint(1)), Ok(()));
    }

    fn bot(n: u8) -> BotId {
        BotId::new_v7(start(), [n; 10]).unwrap()
    }

    #[test]
    fn bot_actions_are_refused_past_their_burst_per_bot_apart_from_other_requests() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        limits.check_bot_action(bot(1)).unwrap();
        limits.check_bot_action(bot(1)).unwrap();

        assert_eq!(
            limits.check_bot_action(bot(1)),
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        assert_eq!(limits.check_bot_action(bot(2)), Ok(()));
        assert_eq!(limits.check_user(user(1)), Ok(()));
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_bot_action(bot(1)), Ok(()));
    }

    #[test]
    fn fresh_sessions_are_refused_past_their_burst_per_bot_apart_from_bot_actions() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        limits.check_fresh_session(bot(1)).unwrap();
        limits.check_fresh_session(bot(1)).unwrap();

        assert_eq!(
            limits.check_fresh_session(bot(1)),
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        assert_eq!(limits.check_fresh_session(bot(2)), Ok(()));
        assert_eq!(limits.check_bot_action(bot(1)), Ok(()));
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_fresh_session(bot(1)), Ok(()));
    }

    #[test]
    fn chat_lines_are_refused_past_their_burst_per_user_apart_from_other_requests() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        limits.check_chat_user(user(1)).unwrap();
        limits.check_chat_user(user(1)).unwrap();

        assert_eq!(
            limits.check_chat_user(user(1)),
            Err(Refused {
                retry_after: Duration::from_millis(500)
            })
        );
        assert_eq!(limits.check_chat_user(user(2)), Ok(()));
        assert_eq!(limits.check_user(user(1)), Ok(()));
        assert_eq!(limits.check_chat_bot(bot(1)), Ok(()));
        clock.advance(Duration::from_millis(500));
        assert_eq!(limits.check_chat_user(user(1)), Ok(()));
    }

    #[test]
    fn chat_lines_are_refused_past_the_bots_chat_rate_per_bot_apart_from_its_actions() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        // `tight` keeps the default chat rate: a burst of 3, one every 3 s.
        for _ in 0..3 {
            limits.check_chat_bot(bot(1)).unwrap();
        }

        assert_eq!(
            limits.check_chat_bot(bot(1)),
            Err(Refused {
                retry_after: Duration::from_secs(3)
            })
        );
        assert_eq!(limits.check_chat_bot(bot(2)), Ok(()));
        assert_eq!(limits.check_bot_action(bot(1)), Ok(()));
        assert_eq!(limits.check_chat_user(user(1)), Ok(()));
        clock.advance(Duration::from_secs(3));
        assert_eq!(limits.check_chat_bot(bot(1)), Ok(()));
    }

    #[test]
    fn a_bots_chat_wait_is_its_chat_rates_interval() {
        let mut config = tight();
        config.chat_per_bot = fleet_core::chat::ChatRate::try_new(7, 2).unwrap();
        let limits = RateLimits::new(&config, Arc::new(ManualClock::new(start())));

        assert_eq!(limits.chat_retry_after(), Duration::from_secs(7));
    }

    #[test]
    fn the_standard_class_spends_nothing() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));

        for _ in 0..10 {
            assert_eq!(
                limits.check_class(RateClass::Standard, ip("192.0.2.10")),
                Ok(())
            );
        }
        assert_eq!(limits.tracked(), 0);
    }

    #[test]
    fn a_class_and_a_user_are_refused_past_their_burst() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));
        for class in [RateClass::Login, RateClass::Refresh, RateClass::Register] {
            for _ in 0..2 {
                limits.check_class(class, ip("192.0.2.10")).unwrap();
            }
            assert!(
                limits.check_class(class, ip("192.0.2.10")).is_err(),
                "{class:?}"
            );
        }
        for _ in 0..2 {
            limits.check_user(user(1)).unwrap();
        }

        assert!(limits.check_user(user(1)).is_err());
        assert_eq!(limits.check_user(user(2)), Ok(()));
    }

    #[test]
    fn an_ipv6_client_is_counted_by_its_64() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));
        limits.check_ip(ip("2001:db8:0:1::1")).unwrap();
        limits.check_ip(ip("2001:db8:0:1::2")).unwrap();

        assert!(limits.check_ip(ip("2001:db8:0:1:ffff::9")).is_err());
        assert_eq!(limits.check_ip(ip("2001:db8:0:2::1")), Ok(()));
    }

    #[test]
    fn refusals_are_counted_per_limit_and_taken_once() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));
        for _ in 0..5 {
            let _ = limits.check_ip(ip("192.0.2.10"));
            let _ = limits.check_class(RateClass::Login, ip("192.0.2.10"));
        }
        for _ in 0..3 {
            let _ = limits.check_user(user(1));
        }
        for _ in 0..3 {
            let _ = limits.check_enroll(ip("192.0.2.10"));
        }
        for _ in 0..4 {
            let _ = limits.check_grant_by_name(user(1));
        }
        for _ in 0..6 {
            let _ = limits.check_connect(fingerprint(1));
        }
        for _ in 0..7 {
            let _ = limits.check_bot_action(bot(1));
        }
        for _ in 0..8 {
            let _ = limits.check_fresh_session(bot(1));
        }
        for _ in 0..9 {
            let _ = limits.check_chat_user(user(1));
        }
        for _ in 0..10 {
            let _ = limits.check_chat_bot(bot(1));
        }
        for _ in 0..11 {
            let _ = limits.check_facts_watch(user(1));
        }
        for _ in 0..20 {
            let _ = limits.check_live_view(user(1));
        }
        for _ in 0..2 {
            limits.facts_session_refused();
        }
        let _held = [limits.open_socket(user(1)), limits.open_socket(user(1))];
        for _ in 0..8 {
            let _ = limits.open_socket(user(1));
        }
        let _ = limits.check_class(RateClass::Refresh, ip("192.0.2.10"));

        assert_eq!(
            limits.take_refusals(),
            Refusals {
                per_ip: 3,
                login: 3,
                refresh: 0,
                register: 0,
                per_user: 1,
                grants_by_name: 2,
                grant_candidates: 0,
                screen_reads: 0,
                facts_watches: 9,
                live_views: 18,
                facts_sessions: 2,
                enroll: 1,
                connect: 4,
                bot_actions: 5,
                fresh_sessions: 6,
                chat_per_user: 7,
                chat_per_bot: 7,
                ws_connections: 8,
            }
        );
        assert_eq!(limits.take_refusals(), Refusals::default());
    }

    /// Each refusal counts in the metrics under its own limit as it happens
    /// (P12.4), beside the minute's summary, which taking doesn't reset.
    #[test]
    fn every_refusal_counts_in_the_metrics_under_its_limit() {
        let metrics = crate::metrics::Metrics::prometheus();
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())))
            .with_metrics(metrics.recording().clone());
        let client = ip("192.0.2.10");
        for _ in 0..3 {
            let _ = limits.check_ip(client);
            for class in [RateClass::Login, RateClass::Refresh, RateClass::Register] {
                let _ = limits.check_class(class, client);
            }
            let _ = limits.check_user(user(1));
            let _ = limits.check_grant_by_name(user(1));
            let _ = limits.check_grant_candidates(user(1));
            let _ = limits.check_enroll(client);
            let _ = limits.check_connect(fingerprint(1));
            let _ = limits.check_bot_action(bot(1));
            let _ = limits.check_fresh_session(bot(1));
            let _ = limits.check_chat_user(user(1));
        }
        let _held = [limits.open_socket(user(1)), limits.open_socket(user(1))];
        let _ = limits.open_socket(user(1));
        limits.facts_session_refused();
        let _ = limits.take_refusals();

        let render = metrics.render().text();
        let value = |limit: &str| {
            let series = format!("afkfleet_rate_limit_refusals_total{{limit=\"{limit}\"}} ");
            render
                .lines()
                .find_map(|line| line.strip_prefix(series.as_str()))
                .map(str::to_owned)
        };
        for limit in [
            "per_ip",
            "login",
            "refresh",
            "register",
            "per_user",
            "grants_by_name",
            "grant_candidates",
            "enroll",
            "connect",
            "bot_actions",
            "fresh_sessions",
            "chat_per_user",
            "facts_sessions",
            "ws_connections",
        ] {
            assert_eq!(value(limit).as_deref(), Some("1"), "{limit}: {render}");
        }
        // Never refused here: still at 0, registered from the start.
        assert_eq!(value("chat_per_bot").as_deref(), Some("0"), "{render}");
    }

    #[test]
    fn refusals_are_empty_only_when_every_count_is_zero() {
        assert!(Refusals::default().is_empty());
        for refusals in [
            Refusals {
                per_ip: 1,
                ..Refusals::default()
            },
            Refusals {
                login: 1,
                ..Refusals::default()
            },
            Refusals {
                refresh: 1,
                ..Refusals::default()
            },
            Refusals {
                register: 1,
                ..Refusals::default()
            },
            Refusals {
                per_user: 1,
                ..Refusals::default()
            },
            Refusals {
                grants_by_name: 1,
                ..Refusals::default()
            },
            Refusals {
                grant_candidates: 1,
                ..Refusals::default()
            },
            Refusals {
                enroll: 1,
                ..Refusals::default()
            },
            Refusals {
                connect: 1,
                ..Refusals::default()
            },
            Refusals {
                bot_actions: 1,
                ..Refusals::default()
            },
            Refusals {
                fresh_sessions: 1,
                ..Refusals::default()
            },
            Refusals {
                chat_per_user: 1,
                ..Refusals::default()
            },
            Refusals {
                chat_per_bot: 1,
                ..Refusals::default()
            },
            Refusals {
                facts_sessions: 1,
                ..Refusals::default()
            },
            Refusals {
                ws_connections: 1,
                ..Refusals::default()
            },
        ] {
            assert!(!refusals.is_empty(), "{refusals:?}");
        }
    }

    #[test]
    fn retain_recent_forgets_a_client_one_interval_after_its_bucket_is_full_again() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        limits.check_ip(ip("192.0.2.10")).unwrap();
        limits
            .check_class(RateClass::Login, ip("192.0.2.10"))
            .unwrap();
        limits.check_user(user(1)).unwrap();
        limits.check_grant_by_name(user(1)).unwrap();
        limits.check_enroll(ip("192.0.2.10")).unwrap();
        limits.check_connect(fingerprint(1)).unwrap();
        limits.check_bot_action(bot(1)).unwrap();
        limits.check_fresh_session(bot(1)).unwrap();
        limits.check_chat_user(user(1)).unwrap();
        clock.advance(Duration::from_millis(400));
        limits.check_ip(ip("198.51.100.10")).unwrap();
        assert_eq!(limits.tracked(), 10);
        // The first nine are full again at 500 ms, the later one at 900 ms;
        // each is dropped one 500 ms interval after that.
        clock.advance(Duration::from_millis(599));
        limits.retain_recent();
        assert_eq!(limits.tracked(), 10, "a millisecond short");

        clock.advance(Duration::from_millis(1));
        limits.retain_recent();

        assert_eq!(limits.tracked(), 1, "only the later client is kept");
        clock.advance(Duration::from_millis(400));
        limits.retain_recent();
        assert_eq!(limits.tracked(), 0);
    }

    /// Every limiter's keys, each counted once: the fourteen hold 1 to 14
    /// keys here, 105 together, so a limiter that's left out, taken off or
    /// multiplied in gives another number.
    #[test]
    fn tracked_is_every_limiters_keys_together() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));
        let nth_ip = |n: u8| IpAddr::from([192, 0, 2, n]);
        let limiters: [&dyn Fn(u8) -> Result<(), Refused>; 14] = [
            &|n| limits.check_ip(nth_ip(n)),
            &|n| limits.check_class(RateClass::Login, nth_ip(n)),
            &|n| limits.check_class(RateClass::Refresh, nth_ip(n)),
            &|n| limits.check_class(RateClass::Register, nth_ip(n)),
            &|n| limits.check_user(user(n)),
            &|n| limits.check_grant_by_name(user(n)),
            &|n| limits.check_grant_candidates(user(n)),
            &|n| limits.check_enroll(nth_ip(n)),
            &|n| limits.check_connect(fingerprint(n)),
            &|n| limits.check_bot_action(bot(n)),
            &|n| limits.check_fresh_session(bot(n)),
            &|n| limits.check_chat_user(user(n)),
            &|n| limits.check_chat_bot(bot(n)),
            &|n| limits.check_facts_watch(user(n)),
        ];

        for (keys, spend) in (1_u8..).zip(limiters) {
            for n in 0..keys {
                spend(n).unwrap();
            }
        }

        assert_eq!(limits.tracked(), 105);
    }

    #[test]
    fn open_sockets_counts_every_users_sockets_until_they_end() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));
        assert_eq!(limits.open_sockets(), 0);

        let first = limits.open_socket(user(1)).unwrap();
        let second = limits.open_socket(user(1)).unwrap();
        let other = limits.open_socket(user(2)).unwrap();
        let all_open = limits.open_sockets();
        drop(second);
        drop(other);
        let one_left = limits.open_sockets();
        drop(first);

        assert_eq!(all_open, 3);
        assert_eq!(one_left, 1);
        assert_eq!(limits.open_sockets(), 0);
    }

    #[test]
    fn retain_recent_forgets_a_bots_chat_one_interval_after_its_bucket_is_full_again() {
        let clock = ManualClock::new(start());
        let limits = RateLimits::new(&tight(), Arc::new(clock.clone()));
        limits.check_chat_bot(bot(1)).unwrap();
        assert_eq!(limits.tracked(), 1);
        // Full again 3 s after one line, and dropped one 3 s interval later.
        clock.advance(Duration::from_millis(5999));
        limits.retain_recent();
        assert_eq!(limits.tracked(), 1, "a millisecond short");

        clock.advance(Duration::from_millis(1));
        limits.retain_recent();

        assert_eq!(limits.tracked(), 0);
    }

    #[test]
    fn the_debug_form_names_the_clock_and_the_count() {
        let limits = RateLimits::new(&tight(), Arc::new(ManualClock::new(start())));

        let shown = format!("{limits:?}");

        assert!(
            shown.starts_with("RateLimits { clock: LimiterClock"),
            "{shown}"
        );
        assert!(shown.contains("tracked: 0"), "{shown}");
    }
}
