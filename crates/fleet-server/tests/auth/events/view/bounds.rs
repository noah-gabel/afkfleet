//! Each bound of the live views through the real route, at it and one past it
//! (ADR-0081, W4): the server's viewers, the server's bots, the agent's bots,
//! and a bot's viewers. What's refused says `machine_full` and never which.

use core::num::NonZeroU32;

use fleet_api_types::live_view::LIVE_VIEW_MAX_VIEWERS;
use fleet_core::authz::Role;
use fleet_proto::control::{VIEWS_LEVEL, ViewSupport};
use fleet_server::config::{LiveViewConfig, Rate, RateLimitConfig};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::super::super::support::{Options, Person, Setup, setup, setup_with};
use super::super::Served;
use super::super::bots::watched;
use super::{VIEWS, asks, until, watching};

const FULL: Option<&str> = Some("machine_full");

async fn bounded(options: SqliteConnectOptions, bots: u32, viewers: u32) -> Setup {
    setup_with(
        options,
        Options {
            limits: RateLimitConfig {
                live_views: Rate::per_minute(NonZeroU32::new(120).unwrap()),
                ..RateLimitConfig::default()
            },
            views: LiveViewConfig::try_new(bots, viewers).unwrap(),
            ..Options::default()
        },
    )
    .await
}

#[sqlx::test(migrations = false)]
async fn as_many_people_watch_as_the_config_says_and_the_next_gets_a_place_that_was_left(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = bounded(options, 16, 2).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let first = watching(&setup, &served, &watched.manager, watched.bot).await;
    // A ticket nobody used yet counts as a view.
    let _ticket = setup.view_ticket(&watched.the_owner, watched.own).await;

    let full = setup.view_refused(&watched.admin, watched.bot).await;
    drop(first);
    until(async || {
        setup
            .view_refused(&watched.admin, watched.bot)
            .await
            .is_none()
    })
    .await;
    let full_again = setup.view_refused(&watched.member, watched.bot).await;

    assert_eq!(full.as_deref(), FULL);
    assert_eq!(full_again.as_deref(), FULL);
}

#[sqlx::test(migrations = false)]
async fn as_many_bots_are_watched_as_the_config_says(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = bounded(options, 1, 32).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let _first = watching(&setup, &served, &watched.manager, watched.bot).await;

    let another_bot = setup.view_refused(&watched.stranger, watched.own).await;
    let the_same = setup.view_refused(&watched.admin, watched.bot).await;

    assert_eq!(another_bot.as_deref(), FULL);
    assert_eq!(the_same, None, "one bot, however many watch it");
}

#[sqlx::test(migrations = false)]
async fn an_agent_sends_the_views_of_as_many_bots_as_its_hello_says(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (_, third) = setup.bot_of(watched.member.id, 30).await;
    let (_, elsewhere) = setup.bot_of(watched.member.id, 31).await;
    let mut stream = setup.holding_views(1, VIEWS, &[watched.bot, watched.own, third]);
    let _another = setup.holding_views(2, VIEWS, &[elsewhere]);
    let served = Served::start(&setup).await;
    let _first = watching(&setup, &served, &watched.manager, watched.bot).await;
    let _second = watching(&setup, &served, &watched.stranger, watched.own).await;

    let a_third = setup.view_refused(&watched.member, third).await;
    let on_another_agent = setup.view_refused(&watched.member, elsewhere).await;

    assert_eq!(a_third.as_deref(), FULL);
    assert_eq!(on_another_agent, None);
    assert_eq!(asks(&mut stream).len(), 2);
}

/// An agent with a level and room for none is a machine that's full.
#[sqlx::test(migrations = false)]
async fn an_agent_with_room_for_none_is_full(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let none = ViewSupport {
        level: VIEWS_LEVEL,
        at_once: 0,
    };
    let _stream = setup.holding_views(1, none, &[watched.bot]);

    let refused = setup.view_refused(&watched.manager, watched.bot).await;

    assert_eq!(refused.as_deref(), FULL);
}

#[sqlx::test(migrations = false)]
async fn eight_people_watch_one_bot_and_no_ninth(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let mut people: Vec<Person> = Vec::new();
    for n in 0..=LIVE_VIEW_MAX_VIEWERS {
        let n = u8::try_from(n).unwrap();
        people.push(
            setup
                .person(50 + n, &format!("admin{n}"), Role::Admin)
                .await,
        );
    }
    let ninth = people.pop().unwrap();
    let mut sockets = Vec::new();
    for one in &people {
        sockets.push(watching(&setup, &served, one, watched.bot).await);
    }

    let refused = setup.view_refused(&ninth, watched.bot).await;
    let another_bot = setup.view_refused(&ninth, watched.own).await;

    assert_eq!(sockets.len(), 8);
    assert_eq!(refused.as_deref(), FULL);
    assert_eq!(another_bot, None);
}
