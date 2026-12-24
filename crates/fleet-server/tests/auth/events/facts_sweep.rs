//! A watch of a bot's live facts ends with its session (Plan.md P18.7;
//! ADR-0063, F6): the sweep asks after a commit whether each session that
//! watches still counts, and what its user may still have, and asks again
//! when it couldn't.

use core::time::Duration;

use fleet_core::authz::GrantLevel;
use fleet_core::id::BotId;
use fleet_core::live::{LivePart, LiveParts};
use fleet_core::system::Clock as _;
use fleet_server::app::auth::SocketSession;
use fleet_server::app::live_facts::{LEASE, LiveFactsSweep};
use fleet_server::ports::store::Store as _;
use serde_json::json;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::super::bots::Stream;
use super::super::support::{Person, Setup, setup, setup_entry};
use super::bots::{Watched, watched};
use super::facts::{asked, vitals};
use super::{PATIENCE, Served, commit_anything, next_event_after_pings, ready};

/// The Viewer and the Controller watch their bot's vitals, over the stream
/// that was asked for them.
async fn both_watch(setup: &Setup) -> (Watched, Stream) {
    let watched = watched(setup).await;
    let mut stream = setup.holding_facts(1, 1, &[watched.bot]);
    for person in [&watched.viewer, &watched.controller] {
        setup.watch(person, &[(watched.bot, &["vitals"])]).await;
    }
    assert_eq!(
        asked(&mut stream),
        [(watched.bot, LiveParts::of([LivePart::Vitals]))]
    );
    (watched, stream)
}

fn sweep(setup: &Setup) -> LiveFactsSweep {
    LiveFactsSweep::new(
        setup.live_events.facts().clone(),
        setup.tokens.clone(),
        setup.live_events.rights().clone(),
    )
}

/// `person`'s session is revoked, as a logout does.
async fn revoke_session(setup: &Setup, person: &Person) {
    let mut tx = setup.db.write().await.unwrap();
    assert!(
        tx.sessions()
            .revoke(person.session, setup.clock.now())
            .await
            .unwrap()
    );
    tx.commit(setup_entry()).await.unwrap();
}

/// The agent was told that nobody watches `bot` any more.
fn ended(bot: BotId) -> [(BotId, LiveParts); 1] {
    [(bot, LiveParts::NONE)]
}

#[sqlx::test(migrations = false)]
async fn a_watch_ends_with_its_session_and_the_others_go_on(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let (watched, mut stream) = both_watch(&setup).await;
    let sweep = sweep(&setup);
    sweep.run_once().await;
    assert_eq!(asked(&mut stream), [], "both sessions count");

    revoke_session(&setup, &watched.viewer).await;
    sweep.run_once().await;
    let after_one = asked(&mut stream);
    revoke_session(&setup, &watched.controller).await;
    sweep.run_once().await;
    let after_both = asked(&mut stream);

    assert_eq!(after_one, [], "the other one still watches");
    assert_eq!(after_both, ended(watched.bot));
}

/// The sessions are read once for a commit, not at every sweep; a read that
/// failed is made again.
#[sqlx::test(migrations = false)]
async fn sessions_are_checked_once_after_a_commit_and_again_when_a_check_failed(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let (watched, mut stream) = both_watch(&setup).await;
    let sweep = sweep(&setup);
    let before = setup.hooked.socket_checks();

    sweep.run_once().await;
    sweep.run_once().await;
    let quiet = setup.hooked.socket_checks() - before;
    commit_anything(&setup).await;
    sweep.run_once().await;
    let committed = setup.hooked.socket_checks() - before;
    for person in [&watched.viewer, &watched.controller] {
        revoke_session(&setup, person).await;
    }
    setup.hooked.fail_socket_checks();
    sweep.run_once().await;
    let failed = asked(&mut stream);
    setup.hooked.answer_socket_checks();
    sweep.run_once().await;
    let again = asked(&mut stream);

    assert_eq!(quiet, 2, "one check a session");
    assert_eq!(committed, 4);
    assert_eq!(
        failed,
        [],
        "a session that can't be checked keeps its lease"
    );
    assert_eq!(again, ended(watched.bot));
}

/// A session that ends right behind the check its watch's request makes: the
/// sweep had already looked at that commit when the lease was made, for
/// another session's sake, and must not wait for the next one.
#[sqlx::test(migrations = false)]
async fn a_lease_made_right_after_its_session_ended_ends_at_the_next_sweep(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let mut stream = setup.holding_facts(1, 1, &[watched.bot]);
    setup
        .watch(&watched.controller, &[(watched.bot, &["vitals"])])
        .await;
    let sweep = sweep(&setup);
    // The viewer's request, judged while their session still counted.
    let found = setup.tokens.authenticate(&watched.viewer.token).await;
    let found = found.unwrap();
    let judged = SocketSession {
        actor: found.actor,
        session_id: found.session_id,
        times: found.times,
    };
    let inventory = LiveParts::of([LivePart::Inventory]);

    revoke_session(&setup, &watched.viewer).await;
    sweep.run_once().await;
    let facts = setup.live_events.facts();
    facts.watch(judged, &[(watched.bot, inventory)]).unwrap();
    let both = asked(&mut stream).pop();
    sweep.run_once().await;
    let after = asked(&mut stream);

    let vitals = LiveParts::of([LivePart::Vitals]);
    assert_eq!(both, Some((watched.bot, vitals.union(inventory))));
    assert_eq!(
        after,
        [(watched.bot, vitals)],
        "the ended session watches on"
    );
}

/// A page renews every ten seconds: each request reads its session once
/// more, and that alone gives the sweep nothing to read.
#[sqlx::test(migrations = false)]
async fn a_renewal_alone_isnt_checked_again(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let (watched, _stream) = both_watch(&setup).await;
    let sweep = sweep(&setup);
    sweep.run_once().await;
    let before = setup.hooked.socket_checks();

    for person in [&watched.viewer, &watched.controller] {
        setup.watch(person, &[(watched.bot, &["vitals"])]).await;
    }
    let renewed = setup.hooked.socket_checks() - before;
    sweep.run_once().await;
    let swept = setup.hooked.socket_checks() - before;

    assert_eq!(renewed, 2, "one read a request");
    assert_eq!(swept, renewed, "the sweep read a session again");
}

/// No socket of the Manager's is open that would judge their rights: the
/// sweep does, so the agent isn't asked for where the bot is for somebody
/// who may not know it, nor for anything for one who may not see it.
#[sqlx::test(migrations = false)]
async fn a_right_lost_without_a_socket_ends_what_the_agent_is_asked_for(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let mut stream = setup.holding_facts(1, 1, &[watched.bot]);
    let wide = ["vitals", "place"].as_slice();
    setup.watch(&watched.manager, &[(watched.bot, wide)]).await;
    let sweep = sweep(&setup);
    sweep.run_once().await;
    asked(&mut stream);
    let (account, manager, by) = (watched.account, watched.manager.id, watched.member.id);

    setup
        .regrant(account, manager, GrantLevel::Control, by)
        .await;
    setup.hooked.fail_rights_reads();
    sweep.run_once().await;
    let unread = asked(&mut stream);
    setup.hooked.answer_rights_reads();
    sweep.run_once().await;
    let lowered = asked(&mut stream);
    setup.revoke(account, manager).await;
    sweep.run_once().await;
    let revoked = asked(&mut stream);

    assert_eq!(unread, [], "the rights couldn't be read");
    assert_eq!(
        lowered,
        [(watched.bot, LiveParts::of([LivePart::Vitals]))],
        "asked for the place still"
    );
    assert_eq!(revoked, ended(watched.bot));
}

/// A commit that changed a right, and no hint that says so: the socket hears
/// of it from the sweep, at the latest.
#[sqlx::test(migrations = false)]
async fn a_socket_hears_of_a_lost_place_from_the_sweep_when_nothing_else_says_so(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_facts(1, 1, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = ready(&setup, &served, &watched.manager.token).await;
    let wide = ["vitals", "place"].as_slice();
    setup.watch(&watched.manager, &[(watched.bot, wide)]).await;
    setup.tell(&stream, watched.bot, vitals(9.0));
    let first = next_event_after_pings(&mut socket).await;
    let (manager, by) = (watched.manager.id, watched.member.id);

    setup
        .regrant(watched.account, manager, GrantLevel::View, by)
        .await;
    sweep(&setup).run_once().await;
    let next = next_event_after_pings(&mut socket).await;

    assert_eq!(first["facts"]["vitals"]["health"], 9.0);
    assert_eq!(next["type"], "bot_facts");
    assert_eq!(next["facts"], json!({ "forgotten": ["place"] }));
}

/// The Viewer is given Manage and watches the place while the sweep still
/// asks after their session: the sweep judges what they watch now on the
/// rights as they are now, not on those from before it asked.
#[sqlx::test(migrations = false)]
async fn a_right_given_while_the_sweep_checks_isnt_taken_back(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let mut stream = setup.holding_facts(1, 1, &[watched.bot]);
    let viewer = &watched.viewer;
    setup.watch(viewer, &[(watched.bot, &["vitals"])]).await;
    asked(&mut stream);
    let sweep = sweep(&setup).with_checks_timeout(PATIENCE);
    // The sweep's check alone: the watch's own goes on meanwhile.
    let mut held = setup.hooked.hold_next_session_check();

    let meanwhile = async {
        held.read(PATIENCE).await;
        let (level, by) = (GrantLevel::Manage, watched.member.id);
        setup.regrant(watched.account, viewer.id, level, by).await;
        setup
            .watch(viewer, &[(watched.bot, &["vitals", "place"])])
            .await;
        held.release();
    };
    tokio::join!(sweep.run_once(), meanwhile);

    let wide = LiveParts::of([LivePart::Vitals, LivePart::Place]);
    assert_eq!(asked(&mut stream), [(watched.bot, wide)]);
}

/// One limit for all of a sweep's checks: while the database doesn't answer,
/// leases still end by their time, however many sessions watch.
#[sqlx::test(migrations = false)]
async fn checks_that_hang_hold_a_sweep_for_one_limit_and_leases_still_end(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let (watched, mut stream) = both_watch(&setup).await;
    let sweep = sweep(&setup).with_checks_timeout(Duration::from_millis(50));
    setup.hooked.hang_socket_checks();

    sweep.run_once().await;
    let hung = setup.hooked.hung_socket_checks();
    setup.clock.advance(LEASE);
    sweep.run_once().await;

    assert_eq!(hung, 1, "each session waited for on its own");
    assert_eq!(asked(&mut stream), ended(watched.bot));
}
