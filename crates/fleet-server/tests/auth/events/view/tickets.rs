//! A live view's ticket (ADR-0081): who gets one, why there's none, what it
//! opens, and that it opens that once.

use core::num::NonZeroU32;
use core::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request};
use fleet_api_types::live_view::LiveViewClose;
use fleet_core::authz::{GrantLevel, Role};
use fleet_core::id::BotId;
use fleet_proto::control::ViewSupport;
use fleet_server::config::{Rate, RateLimitConfig};
use fleet_server::ports::tokens::{TokenKind, Tokens as _};
use fleet_testkit::log_capture;
use fleet_testkit::system::SeededRandom;
use secrecy::{ExposeSecret as _, SecretString};
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::super::super::support::{Meanwhile, Options, Person, T0, at, setup, setup_with};
use super::super::bots::watched;
use super::super::{PATIENCE, Served, connect, open as open_events, ticket as events_ticket};
use super::{VIEWS, WAITS, asks, closed, message, next, open, path, watching};

/// A ticket of the right shape that was never issued.
fn never_issued() -> SecretString {
    fleet_server::infra::crypto::tokens::Sha256Tokens::new(std::sync::Arc::new(SeededRandom::new(
        99,
    )))
    .mint(TokenKind::LiveViewTicket)
    .unwrap()
    .token
}

/// The whole way: a ticket, its socket, the agent asked only then, and its
/// picture. Used again, the ticket opens nothing.
#[sqlx::test(migrations = false)]
async fn a_ticket_opens_one_view_and_its_agent_is_asked_only_then(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let mut stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;

    let seen = setup.ask_view(by, bot, false).await;
    let asked_by_the_ticket = asks(&mut stream);
    let ticket = SecretString::from(seen.body["ticket"].as_str().unwrap());
    let mut socket = open(&served, by, bot, &ticket).await.unwrap();
    let first = next(&mut socket).await;
    let asked_by_the_socket = asks(&mut stream);
    setup.view_begins(&stream, bot, b"begins");
    setup.view_sends(&stream, bot, b"goes on", false);
    let again = open(&served, by, bot, &ticket).await.unwrap_err();

    assert_eq!(seen.status, 200, "{}", seen.text);
    assert_eq!(seen.headers["cache-control"], "no-store");
    assert_eq!(seen.body["expires_in"], 30);
    assert_eq!(seen.body.as_object().unwrap().len(), 2, "{}", seen.text);
    assert!(ticket.expose_secret().starts_with("afk_vt_"));
    assert_eq!(ticket.expose_secret().len(), 50);
    assert_eq!(asked_by_the_ticket, []);
    assert_eq!(first, WAITS);
    assert_eq!(asked_by_the_socket, [(bot, Some(1))]);
    assert_eq!(next(&mut socket).await, message(b"begins"));
    assert_eq!(next(&mut socket).await, message(b"goes on"));
    assert_eq!(again.status, 404);
}

/// Malformed, unknown, used, over, replaced, another person's, another
/// session's, another bot's, and a live events socket's: one answer for all,
/// so that nobody learns which it was. And no ticket for a view opens the live
/// events.
#[sqlx::test(migrations = false)]
async fn every_ticket_that_opens_nothing_gets_the_same_404(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.the_owner);
    let (session, token) = setup.session_of(by.id).await;
    let elsewhere = Person {
        id: by.id,
        session,
        token,
    };
    let served = Served::start(&setup).await;
    let mut refusals = Vec::new();
    let mut present = async |case: &'static str, ticket: SecretString| {
        refusals.push((case, open(&served, by, bot, &ticket).await.unwrap_err()));
    };

    for (case, text) in [
        ("malformed", "nope".to_owned()),
        ("empty", String::new()),
        ("not UTF-8", "%FF%FE".to_owned()),
        ("too long", "x".repeat(65)),
    ] {
        present(case, SecretString::from(text)).await;
    }
    present("unknown", never_issued()).await;
    present(
        "a live events socket's",
        events_ticket(&setup, &by.token).await,
    )
    .await;
    let replaced = setup.view_ticket(by, bot).await;
    let used = setup.view_ticket(by, bot).await;
    present("replaced", replaced).await;
    let socket = open(&served, by, bot, &used).await.unwrap();
    present("used", used).await;
    drop(socket);
    let over = setup.view_ticket(by, bot).await;
    setup.clock.advance(Duration::from_secs(30));
    present("over", over).await;
    let admins = setup.view_ticket(&watched.admin, bot).await;
    present("another person's", admins).await;
    let other_sessions = setup.view_ticket(&elsewhere, bot).await;
    present("another session's", other_sessions).await;
    let other_bots = setup.view_ticket(by, watched.own).await;
    present("another bot's", other_bots).await;

    let (_, first) = &refusals[0];
    assert_eq!(first.status, 404);
    assert_eq!(first.body["error"]["code"], "not_found");
    for (case, refused) in &refusals {
        assert_eq!(refused, first, "{case}");
    }
    assert_eq!(refusals.len(), 12);
    let views = setup.view_ticket(by, bot).await;
    let at_the_events = open_events(&served, &by.token, &views).await.unwrap_err();
    assert_eq!(&at_the_events, first);
    assert!(open(&served, by, bot, &views).await.is_ok(), "still whole");
}

/// A ticket somebody presents who it isn't for is gone for its person too: it
/// was seen by another one.
#[sqlx::test(migrations = false)]
async fn a_ticket_presented_by_somebody_else_is_gone(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let ticket = setup.view_ticket(&watched.manager, watched.bot).await;

    let by_another = open(&served, &watched.admin, watched.bot, &ticket).await;
    let by_its_own = open(&served, &watched.manager, watched.bot, &ticket).await;

    assert_eq!(by_another.unwrap_err().status, 404);
    assert_eq!(by_its_own.unwrap_err().status, 404);
}

/// As the bot's coordinates: Manage, and below that 403, or 404 for who can't
/// see the bot. The socket's route says the same before it looks at a ticket.
#[sqlx::test(migrations = false)]
async fn a_view_needs_manage_on_both_routes(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let unknown = BotId::new_v7(at(T0), [0xEE; 10]).unwrap();

    for (who, by, bot, status) in [
        ("the Owner", &watched.the_owner, watched.bot, 200),
        ("an Admin", &watched.admin, watched.bot, 200),
        ("its owner", &watched.member, watched.bot, 200),
        ("Manage", &watched.manager, watched.bot, 200),
        ("Control", &watched.controller, watched.bot, 403),
        ("View", &watched.viewer, watched.bot, 403),
        ("a stranger", &watched.stranger, watched.bot, 404),
        ("no such bot", &watched.the_owner, unknown, 404),
    ] {
        let seen = setup.ask_view(by, bot, false).await;
        let refused = open(&served, by, bot, &never_issued()).await.unwrap_err();

        assert_eq!(seen.status, status, "{who}: {}", seen.text);
        // With Manage it's the ticket that opens nothing.
        let at_the_socket = if status == 200 { 404 } else { status };
        assert_eq!(refused.status, at_the_socket, "{who}");
    }
    let malformed = setup
        .post(
            "/api/v1/bots/nope/view",
            Some(&watched.the_owner.token),
            Some(json!({ "take_over": false })),
        )
        .await;
    assert_eq!(malformed.status, 404, "{}", malformed.text);
}

#[sqlx::test(migrations = false)]
async fn without_a_session_both_routes_are_401_and_the_ticket_stays_whole(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let served = Served::start(&setup).await;
    let ticket = setup.view_ticket(by, bot).await;

    let asked = setup
        .post(&path(bot), None, Some(json!({ "take_over": false })))
        .await;
    let target = format!("{}?ticket={}", path(bot), ticket.expose_secret());
    let connected = connect(&served, None, &target).await.unwrap_err();

    assert_eq!(asked.status, 401);
    assert_eq!(connected.status, 401);
    assert_eq!(connected.headers["www-authenticate"], "Bearer");
    assert!(open(&served, by, bot, &ticket).await.is_ok());
}

/// The request has no rule a value of the right shape could break, so there's
/// no 422.
#[sqlx::test(migrations = false)]
async fn a_body_of_another_shape_is_400_and_gives_no_ticket(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);

    for body in [
        json!({}),
        json!({ "take_over": null }),
        json!({ "take_over": "true" }),
        json!({ "take_over": false, "bot": bot.to_string() }),
        json!(false),
    ] {
        let seen = setup
            .post(&path(bot), Some(&by.token), Some(body.clone()))
            .await;

        assert_eq!(seen.status, 400, "{body}: {}", seen.text);
        assert_eq!(seen.code(), "bad_request", "{body}");
    }
    let none = setup.post(&path(bot), Some(&by.token), None).await;
    assert_eq!(none.status, 415, "{}", none.text);
}

/// What ends the right to watch while a request's body is on its way.
#[derive(Debug, Clone, Copy)]
enum Late {
    SessionRevoked,
    GrantRevoked,
    GrantLowered,
}

/// The headers may have been judged long before the body came.
async fn a_ticket_asked_for_meanwhile(options: SqliteConnectOptions, late: Late, status: u16) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let change = match late {
        Late::SessionRevoked => Meanwhile::RevokeSession(by.session),
        Late::GrantRevoked => Meanwhile::RevokeGrant(watched.account, by.id),
        Late::GrantLowered => Meanwhile::SetGrant(
            watched.account,
            by.id,
            GrantLevel::Control,
            watched.member.id,
        ),
    };
    let hooked = setup.hooked.clone();
    let body = futures_util::stream::once(async move {
        hooked.apply(change).await;
        Ok::<_, core::convert::Infallible>(json!({ "take_over": false }).to_string())
    });
    let request = Request::builder()
        .method(Method::POST)
        .uri(path(bot))
        .header(
            "authorization",
            format!("Bearer {}", by.token.expose_secret()),
        )
        .header("content-type", "application/json")
        .body(Body::from_stream(body))
        .unwrap();

    let seen = setup.send(request).await;

    assert_eq!(seen.status, status, "{}", seen.text);
    assert!(!seen.text.contains("afk_vt_"));
}

#[sqlx::test(migrations = false)]
async fn a_session_revoked_while_the_body_is_on_its_way_gets_no_ticket(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_ticket_asked_for_meanwhile(options, Late::SessionRevoked, 401).await;
}

#[sqlx::test(migrations = false)]
async fn a_grant_revoked_while_the_body_is_on_its_way_gives_no_ticket(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_ticket_asked_for_meanwhile(options, Late::GrantRevoked, 404).await;
}

#[sqlx::test(migrations = false)]
async fn a_grant_lowered_while_the_body_is_on_its_way_gives_no_ticket(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_ticket_asked_for_meanwhile(options, Late::GrantLowered, 403).await;
}

/// A ticket is no right: who lost theirs since opens nothing with it.
#[sqlx::test(migrations = false)]
async fn a_ticket_opens_nothing_once_its_person_may_not_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let mut stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let ticket = setup.view_ticket(by, bot).await;

    setup
        .regrant(
            watched.account,
            by.id,
            GrantLevel::Control,
            watched.member.id,
        )
        .await;
    let lowered = open(&served, by, bot, &ticket).await.unwrap_err();
    setup.revoke(watched.account, by.id).await;
    let revoked = open(&served, by, bot, &ticket).await.unwrap_err();

    assert_eq!((lowered.status, revoked.status), (403, 404));
    assert_eq!(asks(&mut stream), [], "nobody's agent was asked");
}

/// No release answers the view by halves: an agent whose hello says level 0,
/// as every one does so far, is the end of each request, whoever asks, and is
/// sent nothing of it.
#[sqlx::test(migrations = false)]
async fn an_agent_at_level_0_ends_every_request_in_agent_too_old(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let without_a_level = ViewSupport {
        level: 0,
        at_once: 2,
    };

    for (n, views) in [(1, ViewSupport::NONE), (2, without_a_level)] {
        let mut stream = setup.holding_views(n, views, &[watched.bot]);
        for by in [
            &watched.the_owner,
            &watched.admin,
            &watched.member,
            &watched.manager,
        ] {
            for take_over in [false, true] {
                let seen = setup.ask_view(by, watched.bot, take_over).await;

                assert_eq!(seen.status, 200, "{}", seen.text);
                assert_eq!(seen.body, json!({ "refused": "agent_too_old" }));
            }
        }
        assert_eq!(asks(&mut stream), [], "{views:?}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_has_no_view(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let setup = setup(options).await;
    let owner = setup.person(2, "owner", Role::Member).await;
    let (_, bot) = setup.bedrock_bot_of(owner.id, 10).await;
    let _stream = setup.holding_views(1, VIEWS, &[bot]);

    let seen = setup.ask_view(&owner, bot, true).await;

    assert_eq!(seen.body, json!({ "refused": "bedrock" }), "{}", seen.text);
}

/// One view a person, over all their sessions. The session that has it gets it
/// back by asking: its client may have lost a connection the server hasn't
/// missed yet.
#[sqlx::test(migrations = false)]
async fn a_person_has_one_view_and_takes_it_over_on_purpose(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let by = &watched.the_owner;
    let (session, token) = setup.session_of(by.id).await;
    let elsewhere = Person {
        id: by.id,
        session,
        token,
    };
    let _stream = setup.holding_views(1, VIEWS, &[watched.bot, watched.own]);
    let served = Served::start(&setup).await;
    let mut first = watching(&setup, &served, by, watched.bot).await;

    let refused = [
        setup.view_refused(&elsewhere, watched.bot).await,
        setup.view_refused(&elsewhere, watched.own).await,
    ];
    let taken_back = setup.view_ticket(by, watched.bot).await;
    let first_ended = next(&mut first).await;
    let mut second = open(&served, by, watched.bot, &taken_back).await.unwrap();
    assert_eq!(next(&mut second).await, WAITS);
    let taken_over = setup.ask_view(&elsewhere, watched.own, true).await;
    let second_ended = next(&mut second).await;

    assert_eq!(
        refused,
        [Some("elsewhere".into()), Some("elsewhere".into())]
    );
    assert_eq!(first_ended, closed(LiveViewClose::TakenOver));
    assert!(taken_over.body["ticket"].is_string(), "{}", taken_over.text);
    assert_eq!(second_ended, closed(LiveViewClose::TakenOver));
}

/// What isn't one WebSocket upgrade with one ticket is refused before the
/// ticket is spent.
#[sqlx::test(migrations = false)]
async fn a_request_that_is_no_upgrade_or_has_another_query_spends_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let served = Served::start(&setup).await;
    let ticket = setup.view_ticket(by, bot).await;
    let text = ticket.expose_secret();
    let target = format!("{}?ticket={text}", path(bot));

    let plain = setup.get(&target, Some(&by.token)).await;
    let head = Request::builder()
        .method(Method::HEAD)
        .uri(&target)
        .header(
            "authorization",
            format!("Bearer {}", by.token.expose_secret()),
        )
        .header("connection", "upgrade")
        .header("upgrade", "websocket")
        .header("sec-websocket-version", "13")
        .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
        .body(Body::empty())
        .unwrap();
    let head = setup.send(head).await;
    let mut queries: Vec<(u16, Value)> = Vec::new();
    for query in [
        String::new(),
        format!("ticket={text}&ticket={text}"),
        format!("ticket={text}&take_over=true"),
    ] {
        let refused = connect(&served, Some(&by.token), &format!("{}?{query}", path(bot)))
            .await
            .unwrap_err();
        queries.push((refused.status, refused.body["error"]["code"].clone()));
    }

    assert_eq!(plain.status, 400, "{}", plain.text);
    assert_eq!(head.status, 405);
    for answer in &queries {
        assert_eq!(answer, &(400, "bad_request".into()));
    }
    assert!(open(&served, by, bot, &ticket).await.is_ok());
}

#[sqlx::test(migrations = false)]
async fn a_connect_that_cant_be_judged_is_503_and_opens_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let served = Served::start(&setup).await;
    let ticket = setup.view_ticket(by, bot).await;

    setup.hooked.fail_socket_checks();
    let unchecked = open(&served, by, bot, &ticket).await.unwrap_err();
    setup.hooked.answer_socket_checks();
    setup.hooked.fail_rights_reads();
    super::super::commit_anything(&setup).await;
    let unjudged = open(&served, by, bot, &ticket).await.unwrap_err();
    let unasked = setup.ask_view(by, bot, false).await;
    setup.hooked.answer_rights_reads();
    let opened = open(&served, by, bot, &ticket).await;
    tokio::time::timeout(PATIENCE, setup.live_events.sockets().shutdown())
        .await
        .unwrap();
    let stopped = open(&served, by, bot, &ticket).await.unwrap_err();

    for refused in [unchecked, unjudged, stopped] {
        assert_eq!(refused.status, 503);
        assert_eq!(refused.body["error"]["code"], "busy");
    }
    assert_eq!(unasked.status, 503, "{}", unasked.text);
    assert!(opened.is_ok(), "its ticket was still whole");
}

/// As every request it spends the caller's own limit, and then the views'.
#[sqlx::test(migrations = false)]
async fn a_ticket_spends_its_persons_limit_and_one_of_its_own(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with(
        options,
        Options {
            limits: RateLimitConfig {
                per_user: Rate::per_second(NonZeroU32::MIN, NonZeroU32::new(4).unwrap()),
                live_views: Rate::per_minute(NonZeroU32::new(2).unwrap()),
                ..RateLimitConfig::default()
            },
            ..Options::default()
        },
    )
    .await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);

    let asked = [
        setup.ask_view(by, bot, false).await,
        setup.ask_view(by, bot, false).await,
        setup.ask_view(by, bot, false).await,
    ];
    let reads = [
        setup.get("/api/v1/me", Some(&by.token)).await,
        setup.get("/api/v1/me", Some(&by.token)).await,
    ];
    let refused = setup.limits.take_refusals();
    let others = setup.ask_view(&watched.admin, bot, false).await;

    assert_eq!(asked.each_ref().map(|seen| seen.status), [200, 200, 429]);
    assert_eq!(asked[2].code(), "rate_limited");
    assert_eq!(asked[2].headers["retry-after"], "30");
    assert_eq!(reads.each_ref().map(|seen| seen.status), [200, 429]);
    assert_eq!((refused.live_views, refused.per_user), (1, 1));
    assert_eq!(others.status, 200, "{}", others.text);
}

/// Nothing is stored and nothing of a bot changes.
#[sqlx::test(migrations = false)]
async fn a_view_is_not_audited(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_views(1, VIEWS, &[watched.bot]);
    let served = Served::start(&setup).await;
    let before = setup.audit().await.len();
    let commits = setup.live_events.rights().count();

    let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;
    setup.view_begins(&stream, watched.bot, b"a picture");
    assert_eq!(next(&mut socket).await, message(b"a picture"));

    assert_eq!(setup.audit().await.len(), before);
    assert_eq!(setup.live_events.rights().count(), commits);
}

/// Neither its ticket nor a byte of its picture, its bot's place or its
/// viewer's name is in any line, at any level, whatever was refused.
#[sqlx::test(migrations = false)]
async fn no_log_line_holds_a_ticket_a_picture_or_a_name(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    const PICTURE: &str = "canary-picture-of-a-base";
    const NAME: &str = "canarywatcher";
    log_capture::install().unwrap();
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let by = setup.person(40, NAME, Role::Admin).await;
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;

    let opened = setup.view_ticket(&by, bot).await;
    let mut socket = open(&served, &by, bot, &opened).await.unwrap();
    setup.view_begins(&stream, bot, PICTURE.as_bytes());
    while next(&mut socket).await != message(PICTURE.as_bytes()) {}
    let _ = open(&served, &by, bot, &opened).await;
    // Of no message: its viewers wait for a new picture, which has a line.
    for _ in 0..200 {
        setup.view_sends(&stream, bot, PICTURE.repeat(4_000).as_bytes(), false);
    }
    drop(socket);
    until_closed(&setup).await;
    let over = setup.view_ticket(&by, bot).await;
    setup.clock.advance(Duration::from_secs(30));
    let _ = open(&served, &by, bot, &over).await;

    assert!(
        log_capture::count(
            "fleet_server::http::handlers::live_view",
            "a live view's ticket was refused"
        ) >= 2,
        "the refusals were logged"
    );
    assert_eq!(
        log_capture::count("fleet_server::app::live_view", "came too fast"),
        1,
        "once, however long it goes on"
    );
    for secret in [
        &opened.expose_secret()["afk_vt_".len()..],
        &over.expose_secret()["afk_vt_".len()..],
        PICTURE,
        NAME,
    ] {
        // The test's own client logs what it sends and reads, in tungstenite.
        log_capture::find(|line| line.contains(secret) && line.contains("fleet")).unwrap();
        let named = log_capture::count("fleet_server::http::view_socket", secret)
            + log_capture::count("fleet_server::app::live_view", secret)
            + log_capture::count("fleet_server::http::handlers::live_view", secret);
        assert_eq!(named, 0);
    }
}

/// Waits until no socket is open.
async fn until_closed(setup: &super::Setup) {
    super::until(async || setup.live_events.sockets().open() == 0).await;
}
