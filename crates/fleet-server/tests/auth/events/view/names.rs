//! "sam is watching" (ADR-0081, W7): the owner of a bot's account reads who
//! watches it, while they have its page open. Nobody else is told, and they're
//! never told about themselves. A name goes at once when its person may not
//! watch any more, whatever the reason.

use core::time::Duration;

use fleet_core::authz::{GrantLevel, Role};
use fleet_core::id::BotId;
use fleet_server::app::live_view::ASK_EVERY;
use fleet_server::ports::live_hints::LiveHints as _;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::super::super::bots::Stream;
use super::super::super::support::{Meanwhile, Person, Setup, setup};
use super::super::bots::{Watched, watched};
use super::super::{Served, Socket, commit_anything, next_event_after_pings, ready};
use super::{VIEWS, message, next, watching};

/// What a page watches.
const PAGE: &[&str] = &["vitals", "place"];

/// A live events socket of `by`, and who the watch that opens `bot`'s page on
/// the same session answers as its watchers.
async fn page(setup: &Setup, served: &Served, by: &Person, bot: BotId) -> (Socket, Value) {
    let socket = ready(setup, served, &by.token).await;
    let answer = setup.watch(by, &[(bot, PAGE)]).await;
    (socket, watchers(&answer))
}

/// Who watches the first bot of a watch's `answer`: nobody is left out of it.
fn watchers(answer: &Value) -> Value {
    answer["bots"][0]
        .get("watchers")
        .cloned()
        .unwrap_or_else(|| json!([]))
}

/// What the next `bot_watchers` of `bot` says.
async fn named(socket: &mut Socket, bot: BotId) -> Value {
    loop {
        let event = next_event_after_pings(socket).await;
        if event["type"] == "bot_watchers" {
            assert_eq!(event["bot_id"], bot.to_string());
            assert_eq!(event.as_object().unwrap().len(), 3, "{event}");
            return event["watchers"].clone();
        }
    }
}

/// What `socket` was told of who watches until now: what's hinted now comes
/// behind it.
async fn told(setup: &Setup, socket: &mut Socket, hint: BotId) -> Vec<Value> {
    setup.events.bots(&[hint]);
    let mut told = Vec::new();
    loop {
        let event = next_event_after_pings(socket).await;
        if event["type"] == "bot_watchers" {
            told.push(event["watchers"].clone());
        }
        if event["type"] == "bot" {
            return told;
        }
    }
}

/// That `socket` was told of nobody.
async fn told_of_nobody(setup: &Setup, socket: &mut Socket, hint: BotId) {
    for names in told(setup, socket, hint).await {
        assert_eq!(names, json!([]));
    }
}

/// `by` watches `bot` and has read a picture.
async fn sees(setup: &Setup, served: &Served, stream: &Stream, by: &Person, bot: BotId) -> Socket {
    let mut socket = watching(setup, served, by, bot).await;
    setup.view_begins(stream, bot, b"a picture");
    assert_eq!(next(&mut socket).await, message(b"a picture"));
    socket
}

/// Another session of `of`.
async fn another_session(setup: &Setup, of: &Person) -> Person {
    let (session, token) = setup.session_of(of.id).await;
    Person {
        id: of.id,
        session,
        token,
    }
}

/// A watched bot, its agent and the app.
async fn began(options: SqliteConnectOptions) -> (Setup, Watched, Stream, Served) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_views(1, VIEWS, &[watched.bot, watched.own]);
    let served = Served::start(&setup).await;
    (setup, watched, stream, served)
}

#[sqlx::test(migrations = false)]
async fn a_bots_owner_reads_who_watches_from_their_first_picture_until_they_leave(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (setup, watched, stream, served) = began(options).await;
    let bot = watched.bot;
    let (mut owner, at_first) = page(&setup, &served, &watched.member, bot).await;

    let mut manager = watching(&setup, &served, &watched.manager, bot).await;
    let before_a_picture = told(&setup, &mut owner, bot).await;
    setup.view_begins(&stream, bot, b"one");
    assert_eq!(next(&mut manager).await, message(b"one"));
    let one = named(&mut owner, bot).await;
    let _the_owner = sees(&setup, &served, &stream, &watched.the_owner, bot).await;
    let two = named(&mut owner, bot).await;
    let answered = setup.watch(&watched.member, &[(bot, PAGE)]).await;
    manager.close(None).await.unwrap();
    let left = named(&mut owner, bot).await;

    assert_eq!(at_first, json!([]));
    assert_eq!(before_a_picture, Vec::<Value>::new());
    assert_eq!(one, json!(["manager"]));
    assert_eq!(two, json!(["manager", "theowner"]));
    assert_eq!(watchers(&answered), two);
    assert_eq!(left, json!(["theowner"]));
}

/// What was told on a page that's closed says nothing about the next one.
#[sqlx::test(migrations = false)]
async fn a_page_opened_again_reads_a_watcher_who_left_and_came_back(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (setup, watched, stream, served) = began(options).await;
    let bot = watched.bot;
    let (mut owner, _) = page(&setup, &served, &watched.member, bot).await;
    let mut manager = sees(&setup, &served, &stream, &watched.manager, bot).await;
    assert_eq!(named(&mut owner, bot).await, json!(["manager"]));

    setup.watch(&watched.member, &[]).await;
    manager.close(None).await.unwrap();
    super::until(async || setup.live_events.sockets().open() == 1).await;
    let reopened = setup.watch(&watched.member, &[(bot, PAGE)]).await;
    setup.clock.advance(ASK_EVERY);
    let _again = sees(&setup, &served, &stream, &watched.manager, bot).await;

    assert_eq!(watchers(&reopened), json!([]));
    assert_eq!(named(&mut owner, bot).await, json!(["manager"]));
}

/// Not whoever manages it, nor the Owner or an Admin, nor the bot's owner
/// without its page.
#[sqlx::test(migrations = false)]
async fn nobody_but_the_owner_with_the_page_open_is_told(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (setup, watched, stream, served) = began(options).await;
    let bot = watched.bot;
    let mut pages = Vec::new();
    for by in [&watched.the_owner, &watched.admin, &watched.manager] {
        pages.push(page(&setup, &served, by, bot).await);
    }
    let second = another_session(&setup, &watched.member).await;
    let mut without_a_page = ready(&setup, &served, &second.token).await;
    let fleet = setup.watch(&second, &[(bot, &["vitals"])]).await;

    let _watching = sees(&setup, &served, &stream, &watched.the_owner, bot).await;
    let _too = sees(&setup, &served, &stream, &watched.manager, bot).await;

    for (socket, _) in &mut pages {
        assert_eq!(told(&setup, socket, bot).await, Vec::<Value>::new());
    }
    assert_eq!(
        told(&setup, &mut without_a_page, bot).await,
        Vec::<Value>::new()
    );
    let of_the_fleet = setup.watch(&second, &[(bot, &["vitals"])]).await;
    for by in [&watched.the_owner, &watched.admin, &watched.manager] {
        let answer = setup.watch(by, &[(bot, PAGE)]).await;
        assert_eq!(watchers(&answer), json!([]));
    }
    for answer in [fleet, of_the_fleet] {
        assert_eq!(watchers(&answer), json!([]));
    }
}

/// Whichever of their sessions they watch on.
#[sqlx::test(migrations = false)]
async fn an_owner_never_reads_their_own_name(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (setup, watched, stream, served) = began(options).await;
    let bot = watched.bot;
    let second = another_session(&setup, &watched.member).await;
    let (mut owner, _) = page(&setup, &served, &watched.member, bot).await;

    let from_another = sees(&setup, &served, &stream, &second, bot).await;
    told_of_nobody(&setup, &mut owner, bot).await;
    drop(from_another);
    super::until(async || setup.live_events.sockets().open() == 1).await;
    // An agent is asked for a bot's picture once in 5 s.
    setup.clock.advance(ASK_EVERY);
    let _from_this = sees(&setup, &served, &stream, &watched.member, bot).await;
    told_of_nobody(&setup, &mut owner, bot).await;
    let alone = setup.watch(&watched.member, &[(bot, PAGE)]).await;
    let _manager = sees(&setup, &served, &stream, &watched.manager, bot).await;
    let with_another = named(&mut owner, bot).await;

    assert_eq!(watchers(&alone), json!([]));
    assert_eq!(with_another, json!(["manager"]));
}

/// Each of these ends the view too, but a name doesn't wait for that, nor does
/// it linger as one whose connection was only lost.
#[sqlx::test(migrations = false)]
async fn a_name_goes_at_once_when_its_person_is_disabled_deleted_or_may_not_watch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (setup, watched, stream, served) = began(options).await;
    let bot = watched.bot;
    let (mut owner, _) = page(&setup, &served, &watched.member, bot).await;
    let deleted = setup.person(30, "deleted", Role::Admin).await;
    let disabled = setup.person(31, "disabled", Role::Admin).await;
    let mut sockets = Vec::new();
    for (by, names) in [
        (&deleted, json!(["deleted"])),
        (&disabled, json!(["deleted", "disabled"])),
        (&watched.manager, json!(["deleted", "disabled", "manager"])),
    ] {
        sockets.push(sees(&setup, &served, &stream, by, bot).await);
        assert_eq!(named(&mut owner, bot).await, names);
    }

    let (id, session) = (deleted.id.to_string(), deleted.session.to_string());
    sqlx::query!("DELETE FROM sessions WHERE id = ?", session)
        .execute(setup.db.write_pool())
        .await
        .unwrap();
    sqlx::query!("DELETE FROM users WHERE id = ?", id)
        .execute(setup.db.write_pool())
        .await
        .unwrap();
    commit_anything(&setup).await;
    let without_the_deleted = named(&mut owner, bot).await;
    setup
        .hooked
        .apply(Meanwhile::DisableUser(disabled.id))
        .await;
    let without_the_disabled = named(&mut owner, bot).await;
    setup
        .regrant(
            watched.account,
            watched.manager.id,
            GrantLevel::View,
            watched.member.id,
        )
        .await;
    let without_the_lowered = named(&mut owner, bot).await;

    assert_eq!(without_the_deleted, json!(["disabled", "manager"]));
    assert_eq!(without_the_disabled, json!(["manager"]));
    assert_eq!(without_the_lowered, json!([]));
}

/// Who owned the account reads that the names are gone, and nothing after. Who
/// owns it now reads who watches, themselves left out.
#[sqlx::test(migrations = false)]
async fn a_bot_whose_account_gets_another_owner_tells_the_new_one_alone(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (setup, watched, stream, served) = began(options).await;
    let bot = watched.bot;
    let (mut before, _) = page(&setup, &served, &watched.member, bot).await;
    let (mut after, _) = page(&setup, &served, &watched.manager, bot).await;
    let _the_owner = sees(&setup, &served, &stream, &watched.the_owner, bot).await;
    assert_eq!(named(&mut before, bot).await, json!(["theowner"]));
    let _manager = sees(&setup, &served, &stream, &watched.manager, bot).await;
    assert_eq!(
        named(&mut before, bot).await,
        json!(["manager", "theowner"])
    );

    let (account, manager) = (watched.account.to_string(), watched.manager.id.to_string());
    sqlx::query!(
        "UPDATE mc_accounts SET owner_user_id = ? WHERE id = ?",
        manager,
        account
    )
    .execute(setup.db.write_pool())
    .await
    .unwrap();
    commit_anything(&setup).await;
    let to_the_old = named(&mut before, bot).await;
    // The new owner's page is opened anew, as the app does for a bot that's
    // theirs now.
    let answered = setup.watch(&watched.manager, &[(bot, PAGE)]).await;
    let to_the_new = named(&mut after, bot).await;
    let _admins = sees(&setup, &served, &stream, &watched.admin, bot).await;
    let later = named(&mut after, bot).await;

    assert_eq!(to_the_old, json!([]));
    assert_eq!(watchers(&answered), json!(["theowner"]));
    assert_eq!(to_the_new, json!(["theowner"]));
    assert_eq!(later, json!(["admin", "theowner"]));
}

/// A connection that breaks and comes back doesn't blink on the owner's page;
/// one that doesn't come back is gone after ten seconds.
#[sqlx::test(migrations = false)]
async fn a_watcher_whose_connection_was_lost_stays_named_for_ten_seconds(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (setup, watched, stream, served) = began(options).await;
    let bot = watched.bot;
    let (mut owner, _) = page(&setup, &served, &watched.member, bot).await;
    let lost = async |socket: Socket| {
        drop(socket.into_inner());
        super::until(async || setup.live_events.sockets().open() == 1).await;
    };
    let first = sees(&setup, &served, &stream, &watched.manager, bot).await;
    assert_eq!(named(&mut owner, bot).await, json!(["manager"]));

    lost(first).await;
    setup.clock.advance(Duration::from_secs(9));
    setup.live_events.views().sweep();
    let meanwhile = told(&setup, &mut owner, bot).await;
    let again = sees(&setup, &served, &stream, &watched.manager, bot).await;
    setup.clock.advance(Duration::from_secs(9));
    setup.live_events.views().sweep();
    let back = told(&setup, &mut owner, bot).await;
    lost(again).await;
    setup.clock.advance(Duration::from_secs(10));
    setup.live_events.views().sweep();

    assert_eq!([meanwhile, back], [Vec::<Value>::new(), Vec::new()]);
    assert_eq!(named(&mut owner, bot).await, json!([]));
}
