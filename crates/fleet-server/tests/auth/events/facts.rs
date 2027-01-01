//! A watched bot's live facts on the socket (Plan.md P18.7; ADR-0063, F6):
//! which sockets get them, that they carry values and are merged, never
//! queued, how much and how often one frame goes, that a revoke ends them
//! for its viewer alone, and that losing Manage ends the place alone.

use core::num::NonZeroU32;
use core::time::Duration;
use std::collections::BTreeMap;

use fleet_api_types::facts::{FACTS_EVENT_MAX_BYTES, FACTS_EVENT_MAX_WEIGHT};
use fleet_core::authz::{GrantLevel, Role};
use fleet_core::id::{AccountId, BotId, UserId};
use fleet_core::live::{
    Food, Health, LiveFacts, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, Place, SlotValue,
    Vitals,
};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::Position;
use fleet_core::script::menu::{Item, ItemData};
use fleet_proto::control::{AgentMessage, BotFacts, ServerMessage, WatchFacts};
use fleet_server::app::events::{EVENT_BUS_CAPACITY, LiveEventKind};
use fleet_server::grpc::registry::Verdict;
use fleet_server::http::ws::SocketTimings;
use fleet_server::ports::live_hints::LiveHints as _;
use fleet_server::ports::store::Store as _;
use fleet_testkit::log_capture;
use secrecy::ExposeSecret as _;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;

use super::super::bots::Stream;
use super::super::support::{Options, Person, Seen, Setup, T0, at, setup, setup_entry, setup_with};
use super::bots::{Watched, agent_event, watched};
use super::{
    Peeking, Piped, Served, Socket, closed, next, next_event, next_event_after_pings, ready, said,
    ticket,
};

/// The watch's route.
pub(super) const WATCH: &str = "/api/v1/events/watch";

const VITALS: &[&str] = &["vitals"];

/// `health` half hearts and 20 of food.
pub(super) fn vitals(health: f32) -> LiveUpdate {
    LiveUpdate::default().with_vitals(Vitals {
        health: Some(Health::try_new(health).unwrap()),
        max_health: None,
        food: Some(Food::try_new(20).unwrap()),
    })
}

/// A watch's body: each bot with the names of its parts.
pub(super) fn body(bots: &[(BotId, &[&str])]) -> Value {
    let bots: Vec<_> = bots
        .iter()
        .map(|(bot, parts)| json!({ "bot_id": bot.to_string(), "parts": parts }))
        .collect();
    json!({ "bots": bots })
}

impl Setup {
    /// `by`'s session sends the watch `body`.
    pub(super) async fn watch_as(&self, by: &Person, body: Value) -> Seen {
        self.request(axum::http::Method::PUT, WATCH, Some(&by.token), Some(body))
            .await
    }

    /// `by`'s session sends the watch `body` behind `meanwhile`, which runs
    /// once the headers were judged: the body is read after them.
    pub(super) async fn watch_late(
        &self,
        by: &Person,
        body: Value,
        meanwhile: impl Future<Output = ()> + Send + 'static,
    ) -> Seen {
        let late = futures_util::stream::once(async move {
            meanwhile.await;
            Ok::<_, core::convert::Infallible>(body.to_string())
        });
        let request = axum::http::Request::builder()
            .method(axum::http::Method::PUT)
            .uri(WATCH)
            .header(
                "authorization",
                format!("Bearer {}", by.token.expose_secret()),
            )
            .header("content-type", "application/json")
            .body(axum::body::Body::from_stream(late))
            .unwrap();
        self.send(request).await
    }

    /// `by`'s session watches `bots`, which must work.
    pub(super) async fn watch(&self, by: &Person, bots: &[(BotId, &[&str])]) -> Value {
        let seen = self.watch_as(by, body(bots)).await;
        assert_eq!(seen.status, 200, "{}", seen.text);
        seen.body
    }

    /// `user`'s grant on `account` is gone.
    pub(super) async fn revoke(&self, account: AccountId, user: UserId) {
        let mut tx = self.db.write().await.unwrap();
        assert!(tx.grants().delete(account, user).await.unwrap());
        tx.commit(setup_entry()).await.unwrap();
    }

    /// `user`'s grant on `account` is `level` from now on.
    pub(super) async fn regrant(
        &self,
        account: AccountId,
        user: UserId,
        level: GrantLevel,
        by: UserId,
    ) {
        let mut tx = self.db.write().await.unwrap();
        assert!(
            tx.grants()
                .set_level(account, user, level, by, at(T0))
                .await
                .unwrap()
        );
        tx.commit(setup_entry()).await.unwrap();
    }

    /// `stream` says `update` of `bot`, as a message on the wire does.
    pub(super) fn tell(&self, stream: &Stream, bot: BotId, update: LiveUpdate) {
        let facts = BotFacts {
            bot_id: bot,
            update,
        };
        let (verdict, _) = self
            .registry
            .admit(&stream.lease, &AgentMessage::Facts(facts.clone()));
        let Verdict::Facts(source) = verdict else {
            panic!("the facts didn't pass: {verdict:?}");
        };
        self.registry.tell_facts(source, facts);
    }
}

/// The watches `stream` was sent since the last look, and nothing else.
pub(super) fn asked(stream: &mut Stream) -> Vec<(BotId, LiveParts)> {
    core::iter::from_fn(|| stream.next())
        .map(|message| match message {
            ServerMessage::WatchFacts(WatchFacts { bot_id, parts }) => (bot_id, parts),
            other => panic!("not a watch: {other:?}"),
        })
        .collect()
}

/// The frame that says `bot` has `health` half hearts and 20 of food.
fn vitals_frame(bot: BotId, health: f32) -> Value {
    json!({
        "type": "bot_facts",
        "bot_id": bot.to_string(),
        "facts": { "vitals": { "health": health, "food": 20 } },
    })
}

/// The frame that says `bot` is no longer seen.
fn removed(bot: BotId) -> Value {
    json!({ "type": "bot_removed", "bot_id": bot.to_string() })
}

/// The app whose sockets take a bot's next facts frame `gap` after the last.
async fn setup_with_gap(options: SqliteConnectOptions, gap: Duration) -> Setup {
    setup_with(
        options,
        Options {
            sockets: SocketTimings {
                facts_gap: gap,
                ..SocketTimings::default()
            },
            ..Options::default()
        },
    )
    .await
}

#[sqlx::test(migrations = false)]
async fn a_change_comes_to_every_socket_of_the_session_that_watches_and_to_no_other(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (session, token) = setup.session_of(watched.viewer.id).await;
    let another = Person {
        id: watched.viewer.id,
        session,
        token,
    };
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut first = ready(&setup, &served, &watched.viewer.token).await;
    let mut second = ready(&setup, &served, &watched.viewer.token).await;
    let mut others = [
        ready(&setup, &served, &another.token).await,
        ready(&setup, &served, &watched.member.token).await,
    ];

    setup.watch(&watched.viewer, &[(watched.bot, VITALS)]).await;
    setup.tell(&stream, watched.bot, vitals(9.5));

    for socket in [&mut first, &mut second] {
        assert_eq!(
            next_event_after_pings(socket).await,
            vitals_frame(watched.bot, 9.5)
        );
    }
    setup.events.bots(&[watched.bot]);
    for socket in &mut others {
        assert_eq!(next_event_after_pings(socket).await["type"], "bot");
    }
}

#[sqlx::test(migrations = false)]
async fn a_socket_that_opens_on_a_live_watch_first_gets_what_is_known(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let mut stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    setup
        .watch(&watched.manager, &[(watched.bot, &["vitals", "place"])])
        .await;
    setup.tell(&stream, watched.bot, vitals(9.5));
    asked(&mut stream);

    let mut socket = ready(&setup, &served, &watched.manager.token).await;

    assert_eq!(
        next_event_after_pings(&mut socket).await,
        json!({
            "type": "bot_facts",
            "bot_id": watched.bot.to_string(),
            "facts": { "forgotten": ["place"], "vitals": { "health": 9.5, "food": 20 } },
        })
    );
    assert_eq!(asked(&mut stream), [], "the agent was asked again");
}

/// A revoke stops the facts of the viewer it's about, who hears
/// `bot_removed` and nothing more of the bot, while the other viewer of the
/// same bot goes on. Once that one stops too, nobody is left who watches.
#[sqlx::test(migrations = false)]
async fn a_revoke_ends_the_facts_of_one_viewer_while_the_others_go_on(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (_, marker) = setup.bot_of(watched.viewer.id, 30).await;
    let mut stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut revoked = ready(&setup, &served, &watched.viewer.token).await;
    let mut other = ready(&setup, &served, &watched.controller.token).await;
    for person in [&watched.viewer, &watched.controller] {
        setup.watch(person, &[(watched.bot, VITALS)]).await;
    }
    setup.tell(&stream, watched.bot, vitals(9.0));
    for socket in [&mut revoked, &mut other] {
        assert_eq!(
            next_event_after_pings(socket).await,
            vitals_frame(watched.bot, 9.0)
        );
    }

    setup.revoke(watched.account, watched.viewer.id).await;
    setup.tell(&stream, watched.bot, vitals(8.0));

    assert_eq!(
        next_event_after_pings(&mut revoked).await,
        removed(watched.bot)
    );
    assert_eq!(
        next_event_after_pings(&mut other).await,
        vitals_frame(watched.bot, 8.0)
    );
    setup.tell(&stream, watched.bot, vitals(7.0));
    assert_eq!(
        next_event_after_pings(&mut other).await,
        vitals_frame(watched.bot, 7.0)
    );
    setup.events.bots(&[marker]);
    assert_eq!(
        next_event_after_pings(&mut revoked).await["bot_id"],
        json!(marker.to_string()),
        "nothing more of the bot came"
    );
    asked(&mut stream);
    setup.watch(&watched.controller, &[]).await;
    assert_eq!(
        asked(&mut stream),
        [(watched.bot, LiveParts::NONE)],
        "the revoked viewer still watches"
    );
}

/// How a viewer loses Manage on the watched bot and still sees it.
#[derive(Debug, Clone, Copy)]
enum Loses {
    /// The Manager's grant is lowered.
    GrantLoweredTo(GrantLevel),
    /// The Admin, who managed a Member's bot, has a grant to see it, and the
    /// Member becomes an Admin.
    OwnerRaised,
}

impl Loses {
    /// Who loses it.
    fn person(self, watched: &Watched) -> &Person {
        match self {
            Self::GrantLoweredTo(_) => &watched.manager,
            Self::OwnerRaised => &watched.admin,
        }
    }

    /// Commits it, and tells the bus what the service that does it tells, and
    /// no more: the bot for a grant, but for a role only that it changed.
    async fn happen(self, setup: &Setup, watched: &Watched) {
        let by = watched.member.id;
        match self {
            Self::GrantLoweredTo(level) => {
                setup
                    .regrant(watched.account, watched.manager.id, level, by)
                    .await;
                setup.events.bots(&[watched.bot]);
            }
            Self::OwnerRaised => {
                let mut tx = setup.db.write().await.unwrap();
                assert!(
                    tx.users()
                        .set_role(watched.member.id, Role::Admin)
                        .await
                        .unwrap()
                );
                tx.commit(setup_entry()).await.unwrap();
                setup.events.role_changed(watched.member.id);
            }
        }
    }
}

/// The next frame of live facts. What the hints make may come before it: the
/// `bot` read anew, and `resync` for an Admin when somebody's role changed.
async fn next_facts(socket: &mut Socket) -> Value {
    loop {
        let frame = next_event_after_pings(socket).await;
        if frame["type"] != "bot" && frame["type"] != "resync" {
            return frame;
        }
    }
}

/// `health`, and where the bot is: at `x` in the overworld.
pub(super) fn vitals_at(health: f32, x: f64) -> LiveUpdate {
    let place = Place::try_new(
        Position::try_new(x, 64.0, 0.5).unwrap(),
        90.0,
        0.0,
        "minecraft:overworld".parse().unwrap(),
    )
    .unwrap();
    vitals(health).with_place(place)
}

/// The viewer who loses Manage hears at once that the place is forgotten,
/// and never of another one, while the rest of their watch goes on. Another
/// one who manages the bot goes on with it all, and once they stop, the
/// agent is asked for no place any more.
async fn the_place_alone_ends(options: SqliteConnectOptions, how: Loses) {
    let setup = setup_with_gap(options, Duration::ZERO).await;
    let watched = watched(&setup).await;
    let (bot, viewer) = (watched.bot, how.person(&watched));
    setup
        .share(
            watched.account,
            watched.admin.id,
            GrantLevel::View,
            watched.member.id,
        )
        .await;
    let mut stream = setup.holding_facts(1, 1, &[bot]);
    let served = Served::start(&setup).await;
    let mut lost = ready(&setup, &served, &viewer.token).await;
    let mut kept = ready(&setup, &served, &watched.the_owner.token).await;
    let wide = ["vitals", "place"].as_slice();
    for person in [viewer, &watched.the_owner] {
        setup.watch(person, &[(bot, wide)]).await;
    }
    asked(&mut stream);
    setup.tell(&stream, bot, vitals_at(9.0, 1.0));
    for socket in [&mut lost, &mut kept] {
        let frame = next_facts(socket).await;
        assert_eq!(frame["facts"]["place"]["x"], 1.0);
    }

    how.happen(&setup, &watched).await;
    let forgotten = next_facts(&mut lost).await;
    setup.tell(&stream, bot, vitals_at(8.0, 2.0));
    let after = next_facts(&mut lost).await;
    let others = next_facts(&mut kept).await;
    let still_asked = asked(&mut stream);
    setup.watch(&watched.the_owner, &[]).await;
    let alone_asked = asked(&mut stream);
    let renewed = setup.watch_as(viewer, body(&[(bot, wide)])).await;
    let without = setup.watch(viewer, &[(bot, VITALS)]).await;

    assert_eq!(
        forgotten,
        json!({
            "type": "bot_facts",
            "bot_id": bot.to_string(),
            "facts": { "forgotten": ["place"] },
        })
    );
    assert_eq!(
        after,
        vitals_frame(bot, 8.0),
        "no place, and the rest goes on"
    );
    assert_eq!(others["facts"]["place"]["x"], 2.0);
    assert_eq!(still_asked, [], "the other one still watches it");
    assert_eq!(alone_asked, [(bot, LiveParts::of([LivePart::Vitals]))]);
    assert_eq!(renewed.status, 403, "{}", renewed.text);
    assert_eq!(
        without["bots"][0]["facts"],
        json!({ "vitals": { "health": 8.0, "food": 20 } })
    );
}

#[sqlx::test(migrations = false)]
async fn a_grant_lowered_to_view_ends_the_place_alone(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    the_place_alone_ends(options, Loses::GrantLoweredTo(GrantLevel::View)).await;
}

#[sqlx::test(migrations = false)]
async fn a_grant_lowered_to_control_ends_the_place_alone(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    the_place_alone_ends(options, Loses::GrantLoweredTo(GrantLevel::Control)).await;
}

#[sqlx::test(migrations = false)]
async fn an_owner_who_becomes_an_admin_ends_another_admins_place_alone(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    the_place_alone_ends(options, Loses::OwnerRaised).await;
}

/// The app whose sockets never give a send up for as long as a test runs, and
/// wait for no gap: what holds a frame back is the client alone.
async fn setup_held_by_the_client(options: SqliteConnectOptions) -> Setup {
    setup_with(
        options,
        Options {
            sockets: SocketTimings {
                facts_gap: Duration::ZERO,
                send_timeout: Duration::from_mins(10),
                ..SocketTimings::default()
            },
            ..Options::default()
        },
    )
    .await
}

/// `by`'s socket once it watches `parts` of `bot` and `first`, told by
/// `stream`, is in its send. That doesn't fit the pipe, so whatever is told
/// from now on waits until the test reads, and not for a time.
async fn held_in_its_first_frame(
    setup: &Setup,
    piped: &Piped,
    by: &Person,
    (bot, parts): (BotId, &[&str]),
    (stream, first): (&Stream, LiveUpdate),
) -> WebSocketStream<Peeking> {
    let ticket = ticket(setup, &by.token).await;
    let mut socket = piped.open(&by.token, &ticket).await;
    assert_eq!(next_event(&mut socket).await, json!({ "type": "ready" }));
    setup.watch(by, &[(bot, parts)]).await;
    setup.tell(stream, bot, first);
    socket.get_mut().written().await;
    socket
}

/// What waits for a bot's next frame holds a place when the grant is
/// lowered: the frame that goes out says that it's forgotten, and holds none.
#[sqlx::test(migrations = false)]
async fn a_place_that_waits_when_the_grant_is_lowered_never_reaches_its_viewer(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_held_by_the_client(options).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let piped = Piped::start(&setup);
    let mut socket = held_in_its_first_frame(
        &setup,
        &piped,
        &watched.manager,
        (watched.bot, &["vitals", "place"]),
        (&stream, vitals_at(9.0, 1.0)),
    )
    .await;

    setup.tell(&stream, watched.bot, vitals_at(8.0, 2.0));
    setup
        .regrant(
            watched.account,
            watched.manager.id,
            GrantLevel::View,
            watched.member.id,
        )
        .await;
    let first = next_event_after_pings(&mut socket).await;
    let next = next_event_after_pings(&mut socket).await;

    assert_eq!(first["facts"]["place"]["x"], 1.0);
    assert_eq!(
        next["facts"],
        json!({ "forgotten": ["place"], "vitals": { "health": 8.0, "food": 20 } })
    );
}

/// The client forgot all it knew of a bot with `bot_removed`. Granted it
/// again, it hears no change on top of nothing: only a new watch says what's
/// known.
#[sqlx::test(migrations = false)]
async fn a_bot_granted_again_says_nothing_until_it_is_watched_anew(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with_gap(options, Duration::ZERO).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.viewer.token).await;
    // The other one goes on, so the server goes on knowing.
    for person in [&watched.viewer, &watched.controller] {
        setup.watch(person, &[(watched.bot, VITALS)]).await;
    }

    // As the grants' service does: the commit, then the bus.
    setup.revoke(watched.account, watched.viewer.id).await;
    setup.events.bots(&[watched.bot]);
    let gone = next_event_after_pings(&mut socket).await;
    setup
        .share(
            watched.account,
            watched.viewer.id,
            GrantLevel::View,
            watched.member.id,
        )
        .await;
    setup.events.bots(&[watched.bot]);
    let back = next_event_after_pings(&mut socket).await;
    setup.tell(&stream, watched.bot, vitals(9.0));
    agent_event(&setup, watched.bot, watched.agent, LiveEventKind::Died);
    let unwatched = next_event_after_pings(&mut socket).await;
    let answer = setup.watch(&watched.viewer, &[(watched.bot, VITALS)]).await;
    setup.tell(&stream, watched.bot, vitals(8.0));
    let anew = next_event_after_pings(&mut socket).await;

    assert_eq!(gone, removed(watched.bot));
    assert_eq!(back["type"], "bot");
    assert_eq!(unwatched["type"], "bot_died");
    assert_eq!(answer["bots"][0]["facts"]["vitals"]["health"], 9.0);
    assert_eq!(anew, vitals_frame(watched.bot, 8.0));
}

/// What waits for a bot's next frame when a revoke lands never goes out:
/// the rights are judged when a frame is sent.
#[sqlx::test(migrations = false)]
async fn facts_that_wait_when_a_revoke_lands_never_reach_its_viewer(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_held_by_the_client(options).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let piped = Piped::start(&setup);
    let mut socket = held_in_its_first_frame(
        &setup,
        &piped,
        &watched.viewer,
        (watched.bot, VITALS),
        (&stream, vitals(9.0)),
    )
    .await;

    setup.tell(&stream, watched.bot, vitals(8.0));
    setup.revoke(watched.account, watched.viewer.id).await;
    let first = next_event_after_pings(&mut socket).await;
    let next = next_event_after_pings(&mut socket).await;

    assert_eq!(first, vitals_frame(watched.bot, 9.0));
    assert_eq!(next, removed(watched.bot));
}

/// Between the change of a viewer's role and their session's check nothing
/// goes out to them (R31), the facts among it.
#[sqlx::test(migrations = false)]
async fn a_lowered_role_mutes_the_facts_until_the_4001(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with(
        options,
        Options {
            sockets: SocketTimings {
                check_gap: Duration::from_secs(1),
                ..SocketTimings::default()
            },
            ..Options::default()
        },
    )
    .await;
    let watched = watched(&setup).await;
    setup
        .share(
            watched.account,
            watched.admin.id,
            GrantLevel::View,
            watched.member.id,
        )
        .await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.admin.token).await;
    setup.watch(&watched.admin, &[(watched.bot, VITALS)]).await;
    // The connect's check and the watch's, then the socket's own after a
    // commit: the next one waits for the gap.
    super::commit_anything(&setup).await;
    setup.hooked.until_socket_checks(3, super::PATIENCE).await;

    let mut tx = setup.db.write().await.unwrap();
    assert!(
        tx.users()
            .set_role(watched.admin.id, Role::Member)
            .await
            .unwrap()
    );
    tx.commit(setup_entry()).await.unwrap();
    setup.tell(&stream, watched.bot, vitals(9.0));

    assert_eq!(
        closed(&mut socket).await,
        said(fleet_api_types::events::SocketClose::Unauthenticated)
    );
}

/// While a client doesn't read, what changes is merged into the newest
/// value: it's never queued, and no value in between is sent.
#[sqlx::test(migrations = false)]
async fn what_waits_for_a_slow_viewer_is_merged(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with_gap(options, Duration::ZERO).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let piped = Piped::start(&setup);
    let ticket = ticket(&setup, &watched.viewer.token).await;
    let mut socket = piped.open(&watched.viewer.token, &ticket).await;
    assert_eq!(next_event(&mut socket).await, json!({ "type": "ready" }));
    setup.watch(&watched.viewer, &[(watched.bot, VITALS)]).await;

    // The first frame doesn't fit the pipe, so the socket is held up in its
    // send while the rest is told.
    setup.tell(&stream, watched.bot, vitals(20.0));
    socket.get_mut().written().await;
    for health in [19.0, 18.0, 17.0, 16.0] {
        setup.tell(&stream, watched.bot, vitals(health));
    }
    setup.events.bots(&[watched.bot]);

    assert_eq!(
        next_event(&mut socket).await,
        vitals_frame(watched.bot, 20.0)
    );
    let mut rest = [next_event(&mut socket).await, next_event(&mut socket).await];
    rest.sort_by_key(|event| event["type"].as_str().map(str::to_owned));
    assert_eq!(rest[0]["type"], "bot", "nothing else on the socket changed");
    assert_eq!(rest[1], vitals_frame(watched.bot, 16.0));
}

/// At most one frame for one bot in the gap; an event that isn't its facts
/// goes out meanwhile.
#[sqlx::test(migrations = false)]
async fn a_bot_has_one_facts_frame_in_the_gap(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with_gap(options, Duration::from_secs(1)).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.viewer.token).await;
    setup.watch(&watched.viewer, &[(watched.bot, VITALS)]).await;
    setup.tell(&stream, watched.bot, vitals(20.0));
    assert_eq!(
        next_event_after_pings(&mut socket).await,
        vitals_frame(watched.bot, 20.0)
    );

    setup.tell(&stream, watched.bot, vitals(19.0));
    agent_event(&setup, watched.bot, watched.agent, LiveEventKind::Died);
    let meanwhile = next_event_after_pings(&mut socket).await;
    setup.tell(&stream, watched.bot, vitals(18.0));
    let after = next_event_after_pings(&mut socket).await;

    assert_eq!(meanwhile["type"], "bot_died");
    assert_eq!(after, vitals_frame(watched.bot, 18.0));
}

/// An item with as much lore as one keeps.
fn heavy() -> LiveItem {
    LiveItem::new(
        Item::new(
            "minecraft:dirt".parse().unwrap(),
            NonZeroU32::MIN,
            ItemData::new(Vec::new()),
        )
        .with_lore(vec!["𝕏".repeat(128); 16]),
        None,
    )
}

/// The heaviest inventory comes in frames no larger than the contract says,
/// one after the other, and they say each slot once.
#[sqlx::test(migrations = false)]
async fn a_heavy_inventory_comes_in_bounded_frames(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with_gap(options, Duration::ZERO).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.viewer.token).await;
    setup
        .watch(&watched.viewer, &[(watched.bot, &["inventory"])])
        .await;
    let inventory = LiveParts::of([LivePart::Inventory]);
    let whole = LiveFacts::new()
        .with_known_slots(
            HotbarSlot::try_from(3).unwrap(),
            LiveSlot::all().map(|slot| (slot, SlotValue::Item(heavy()))),
        )
        .whole(inventory);
    let weight = whole.weight();

    for piece in whole.split() {
        setup.tell(&stream, watched.bot, piece);
    }

    let mut slots: BTreeMap<u64, usize> = BTreeMap::new();
    let mut held = Vec::new();
    let mut frames = 0;
    while slots.len() < LiveSlot::all().count() {
        let text = match next(&mut socket).await {
            Some(Message::Text(text)) => text,
            Some(Message::Ping(_)) => continue,
            other => panic!("not an event: {other:?}"),
        };
        assert!(text.len() <= FACTS_EVENT_MAX_BYTES, "{} bytes", text.len());
        let frame: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(frame["type"], "bot_facts");
        frames += 1;
        held.extend(frame["facts"]["held"].as_u64());
        for slot in frame["facts"]["slots"].as_array().into_iter().flatten() {
            *slots.entry(slot["slot"].as_u64().unwrap()).or_default() += 1;
        }
    }
    assert!(slots.values().all(|times| *times == 1), "{slots:?}");
    assert_eq!(held, [3]);
    assert!(
        frames >= weight.div_ceil(FACTS_EVENT_MAX_WEIGHT),
        "{frames}"
    );
}

/// The place in `events` of the first of `kind`.
fn first_of(events: &[Value], kind: &str) -> Option<usize> {
    events.iter().position(|event| event["type"] == kind)
}

/// Every event `socket` sends until one of each of `kinds` came.
async fn until_each(socket: &mut Socket, kinds: [&str; 2]) -> Vec<Value> {
    let mut events = Vec::new();
    while kinds.iter().any(|kind| first_of(&events, kind).is_none()) {
        events.push(next_event_after_pings(socket).await);
    }
    events
}

/// A stream of events never holds the facts up.
#[sqlx::test(migrations = false)]
async fn facts_come_between_the_events_that_wait(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with_gap(options, Duration::ZERO).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.viewer.token).await;
    setup.watch(&watched.viewer, &[(watched.bot, VITALS)]).await;

    for _ in 0..EVENT_BUS_CAPACITY / 2 {
        agent_event(&setup, watched.bot, watched.agent, LiveEventKind::Died);
    }
    setup.tell(&stream, watched.bot, vitals(9.0));
    let events = until_each(&mut socket, ["bot_facts", "bot_died"]).await;

    assert!(events.len() <= 4, "{} events came first", events.len());
}

/// Nor do the facts of many bots hold an event up.
#[sqlx::test(migrations = false)]
async fn an_event_comes_between_the_facts_that_wait(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with_gap(options, Duration::ZERO).await;
    let watched = watched(&setup).await;
    let mut bots = Vec::new();
    for n in 30..80 {
        bots.push(setup.bot_of(watched.member.id, n).await.1);
    }
    let stream = setup.holding_facts(1, 1, &bots);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.member.token).await;
    let parts: Vec<_> = bots.iter().map(|bot| (*bot, VITALS)).collect();
    setup.watch(&watched.member, &parts).await;

    for bot in &bots {
        setup.tell(&stream, *bot, vitals(9.0));
    }
    agent_event(&setup, watched.bot, watched.agent, LiveEventKind::Died);
    let mut events = until_each(&mut socket, ["bot_facts", "bot_died"]).await;

    assert!(events.len() <= 4, "{} events came first", events.len());
    while events.len() <= bots.len() {
        events.push(next_event_after_pings(&mut socket).await);
    }
    let mut told: Vec<_> = events
        .iter()
        .filter(|event| event["type"] == "bot_facts")
        .map(|event| event["bot_id"].as_str().unwrap().to_owned())
        .collect();
    told.sort_unstable();
    let mut every: Vec<_> = bots.iter().map(ToString::to_string).collect();
    every.sort_unstable();
    assert_eq!(told, every, "each bot's facts came once");
}

/// The facts aren't on the bus, so a socket that lagged behind it says
/// `resync` as ever and still gets the newest facts.
#[sqlx::test(migrations = false)]
async fn a_socket_that_lagged_behind_the_bus_still_gets_the_facts(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with_gap(options, Duration::ZERO).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.viewer.token).await;
    setup.watch(&watched.viewer, &[(watched.bot, VITALS)]).await;

    setup.tell(&stream, watched.bot, vitals(9.0));
    for _ in 0..=EVENT_BUS_CAPACITY {
        agent_event(&setup, watched.bot, watched.agent, LiveEventKind::Died);
    }
    setup.tell(&stream, watched.bot, vitals(8.0));
    let events = until_each(&mut socket, ["bot_facts", "resync"]).await;

    let facts = first_of(&events, "bot_facts").unwrap();
    assert_eq!(events[facts], vitals_frame(watched.bot, 8.0));
}

/// Where a bot stands and what its items say is in no line of the server's,
/// at any level.
#[sqlx::test(migrations = false)]
async fn no_log_line_holds_a_coordinate_or_an_items_text(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    const NAME: &str = "canary item name";
    log_capture::install().unwrap();
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.manager.token).await;
    let close = ["place", "inventory"].as_slice();
    setup.watch(&watched.manager, &[(watched.bot, close)]).await;
    let place = Place::try_new(
        Position::try_new(48_151.625, 64.0, -16_233.5).unwrap(),
        90.0,
        0.0,
        "minecraft:overworld".parse().unwrap(),
    )
    .unwrap();
    let item = Item::new(
        "minecraft:paper".parse().unwrap(),
        NonZeroU32::MIN,
        ItemData::new(Vec::new()),
    )
    .named(NAME);

    setup.tell(
        &stream,
        watched.bot,
        LiveUpdate::default()
            .with_place(place)
            .with_held(HotbarSlot::try_from(0).unwrap())
            .with_slot(LiveSlot::FIRST, SlotValue::Item(LiveItem::new(item, None))),
    );
    let frame = next_event_after_pings(&mut socket).await;
    let answer = setup.watch(&watched.manager, &[(watched.bot, close)]).await;
    // Told faster than anyone may: those are lost, which has a line.
    for _ in 0..40 {
        setup.tell(&stream, watched.bot, vitals(9.0));
    }

    assert_eq!(frame["facts"]["place"]["x"], 48_151.625);
    assert_eq!(answer["bots"][0]["facts"]["slots"][0]["item"]["name"], NAME);
    for canary in ["48151.6", "16233.5", NAME] {
        // The test's own client logs what it reads, in tungstenite.
        log_capture::find(|line| line.contains(canary) && line.contains("fleet"))
            .and_then(|()| log_capture::check_absent_except(canary, "tungstenite::protocol"))
            .unwrap();
    }
}
