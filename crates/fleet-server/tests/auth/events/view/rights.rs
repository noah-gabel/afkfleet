//! What ends a live view with its viewer's rights (ADR-0081, W9): every way to
//! lose them, and the gate before each frame. What holds: **once the request
//! that took the right away is answered, no frame made later goes out,** however
//! many commits come meanwhile and however slowly they're read.

use core::cell::Cell;
use core::time::Duration;

use fleet_api_types::live_view::LiveViewClose;
use fleet_core::authz::{GrantLevel, Role};
use fleet_core::system::Clock as _;
use fleet_proto::control::ViewLacks;
use fleet_server::http::ws::SocketTimings;
use fleet_server::ports::store::Store as _;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::time::{sleep, timeout};

use super::super::super::support::{
    Meanwhile, Options, Person, Setup, setup, setup_entry, setup_with,
};
use super::super::bots::{Watched, watched};
use super::super::{PATIENCE, Served, Socket, commit_anything};
use super::{Frame, VIEWS, closed, message, next, watching};

/// The app whose sockets check their session, and let the rights they judge on
/// be outrun, for `gap` at most.
async fn setup_with_gap(options: SqliteConnectOptions, gap: Duration) -> Setup {
    setup_with(
        options,
        Options {
            sockets: SocketTimings {
                check_gap: gap,
                ..SocketTimings::default()
            },
            ..Options::default()
        },
    )
    .await
}

/// Eight people watch. One after the other loses the right in another way, and
/// reads the close and nothing that was sent behind the answer, while the
/// others go on.
#[sqlx::test(migrations = false)]
async fn whoever_loses_the_right_sees_no_further_frame_while_the_others_go_on(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let by = watched.member.id;
    let second_admin = setup.person(30, "secondadmin", Role::Admin).await;
    let mut managers = Vec::new();
    for n in 31..=33 {
        let one = setup.person(n, &format!("manager{n}"), Role::Member).await;
        setup
            .share(watched.account, one.id, GrantLevel::Manage, by)
            .await;
        managers.push(one);
    }
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut people: Vec<(&str, Socket)> = Vec::new();
    for (name, one) in [
        ("the Owner", &watched.the_owner),
        ("revoked", &watched.manager),
        ("lowered", &managers[0]),
        ("disabled", &managers[1]),
        ("logged out", &managers[2]),
        ("demoted", &watched.admin),
        ("an Admin", &second_admin),
        ("the bot's owner", &watched.member),
    ] {
        people.push((name, watching(&setup, &served, one, bot).await));
    }
    setup.view_begins(&stream, bot, b"begins");
    for (name, socket) in &mut people {
        assert_eq!(next(socket).await, message(b"begins"), "{name}");
    }

    for (n, (change, leave)) in [
        (
            Meanwhile::RevokeGrant(watched.account, watched.manager.id),
            vec![("revoked", LiveViewClose::NotAllowed)],
        ),
        (
            Meanwhile::SetGrant(watched.account, managers[0].id, GrantLevel::Control, by),
            vec![("lowered", LiveViewClose::NotAllowed)],
        ),
        (
            Meanwhile::DisableUser(managers[1].id),
            vec![("disabled", LiveViewClose::Unauthenticated)],
        ),
        (
            Meanwhile::RevokeSession(managers[2].session),
            vec![("logged out", LiveViewClose::Unauthenticated)],
        ),
        (
            Meanwhile::SetRole(watched.admin.id, Role::Member),
            vec![("demoted", LiveViewClose::Unauthenticated)],
        ),
        // The bot is an Admin's from now on, which another Admin doesn't manage.
        (
            Meanwhile::SetRole(watched.member.id, Role::Admin),
            vec![
                ("an Admin", LiveViewClose::NotAllowed),
                ("the bot's owner", LiveViewClose::Unauthenticated),
            ],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let late = [u8::try_from(n).unwrap(); 3];

        setup.hooked.apply(change).await;
        setup.view_sends(&stream, bot, &late, false);

        for (gone, close) in leave {
            let at = people.iter().position(|(name, _)| *name == gone).unwrap();
            let (_, mut socket) = people.remove(at);
            assert_eq!(next(&mut socket).await, closed(close), "{gone}");
        }
        for (name, socket) in &mut people {
            assert_eq!(next(socket).await, message(&late), "{name}, step {n}");
        }
    }
    assert_eq!(people.len(), 1);
}

/// With no frame to send either.
#[sqlx::test(migrations = false)]
async fn a_view_without_a_picture_ends_with_its_right_too(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;

    setup.revoke(watched.account, watched.manager.id).await;

    assert_eq!(next(&mut socket).await, closed(LiveViewClose::NotAllowed));
}

#[sqlx::test(migrations = false)]
async fn the_view_of_a_bot_whose_account_is_deleted_ends(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.the_owner, watched.bot).await;

    let mut tx = setup.db.write().await.unwrap();
    tx.accounts()
        .delete(watched.account, setup.clock.now())
        .await
        .unwrap();
    tx.commit(setup_entry()).await.unwrap();

    assert_eq!(next(&mut socket).await, closed(LiveViewClose::NotAllowed));
}

/// What a viewer read until their view ended; `so_far` counts along.
async fn read_to_the_end(socket: &mut Socket, so_far: &Cell<u16>) -> (Vec<u16>, Frame) {
    let mut read = Vec::new();
    loop {
        match next(socket).await {
            Frame::Message(data) => read.push(u16::from_be_bytes([data[0], data[1]])),
            end => return (read, end),
        }
        so_far.set(so_far.get() + 1);
    }
}

/// An agent that sends all the time, and a revoke that lands anywhere between
/// two frames, or within one: nothing sent behind its answer is read. With
/// `storm`, somebody commits all the time too.
async fn nothing_behind_the_answer(options: SqliteConnectOptions, storm: bool) {
    const ROUNDS: u16 = 12;
    const BEHIND: u16 = 30;
    // So that on a slow machine nobody is overtaken, and no agent too fast.
    const AHEAD: u16 = 64;
    const MOST: u16 = 4_000;
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;

    for round in 0..ROUNDS {
        if round > 0 {
            setup.clock.advance(Duration::from_secs(10));
            setup
                .share(
                    watched.account,
                    by.id,
                    GrantLevel::Manage,
                    watched.member.id,
                )
                .await;
        }
        let mut socket = watching(&setup, &served, by, bot).await;
        setup.view_begins(&stream, bot, &0_u16.to_be_bytes());
        let answered = Cell::new(None);
        let sent = Cell::new(1_u16);
        let so_far = Cell::new(0);
        let sending = async {
            loop {
                let n = sent.get();
                match answered.get() {
                    Some(answered) if n >= answered + BEHIND => break,
                    None if n >= MOST.min(so_far.get() + AHEAD) => {
                        sleep(Duration::from_millis(1)).await;
                        continue;
                    }
                    _ => {}
                }
                setup.view_sends(&stream, bot, &n.to_be_bytes(), false);
                sent.set(n + 1);
                tokio::task::yield_now().await;
            }
        };
        let revoking = async {
            sleep(Duration::from_millis(u64::from(round))).await;
            setup.revoke(watched.account, by.id).await;
            answered.set(Some(sent.get()));
        };
        let committing = async {
            while storm && answered.get().is_none_or(|n| sent.get() < n + BEHIND) {
                commit_anything(&setup).await;
            }
        };
        let reading = read_to_the_end(&mut socket, &so_far);
        let all = async { tokio::join!(sending, revoking, committing, reading) };
        let ((), (), (), (read, end)) = timeout(PATIENCE, all).await.expect("it ends");

        let answered = answered.get().unwrap();
        assert_eq!(end, closed(LiveViewClose::NotAllowed), "round {round}");
        assert!(
            read.iter().all(|n| *n < answered),
            "round {round}: {answered} was the first behind the answer, and {:?} came",
            read.last()
        );
        let whole: Vec<u16> = (0..).take(read.len()).collect();
        assert_eq!(read, whole, "round {round}: none left out");
    }
}

#[sqlx::test(migrations = false)]
async fn nothing_sent_behind_a_revokes_answer_goes_out(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    nothing_behind_the_answer(options, false).await;
}

#[sqlx::test(migrations = false)]
async fn nothing_sent_behind_a_revokes_answer_goes_out_while_others_write(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    nothing_behind_the_answer(options, true).await;
}

/// A commit lands during every read of the rights, as on a server where
/// somebody always writes: no frame waits for a moment without one.
#[sqlx::test(migrations = false)]
async fn a_writer_that_never_rests_holds_no_frame_back(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    // So long that no read here takes longer.
    let setup = setup_with_gap(options, PATIENCE).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, bot).await;
    setup.hooked.commit_during_next_rights_reads(u32::MAX);
    let before = setup.hooked.rights_reads();

    setup.view_begins(&stream, bot, &[0]);
    for n in 1..=5_u8 {
        assert_eq!(next(&mut socket).await, message(&[n - 1]));
        commit_anything(&setup).await;
        setup.view_sends(&stream, bot, &[n], false);
    }
    assert_eq!(next(&mut socket).await, message(&[5]));

    let reads = setup.hooked.rights_reads() - before;
    assert!(reads <= 12, "{reads} reads for six frames");
}

/// Rights that took longer than the gap to read, and that commits outran, are
/// read three times at most. Then the frame isn't sent, and the view closes as
/// busy: the app opens it again, which begins a new picture.
#[sqlx::test(migrations = false)]
async fn rights_outrun_three_times_end_the_view_as_busy_without_the_frame(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    // Every read takes longer than that.
    let setup = setup_with_gap(options, Duration::ZERO).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, bot).await;
    setup.view_begins(&stream, bot, b"begins");
    assert_eq!(next(&mut socket).await, message(b"begins"));

    setup.hooked.commit_during_next_rights_reads(u32::MAX);
    let before = setup.hooked.rights_reads();
    commit_anything(&setup).await;
    setup.view_sends(&stream, bot, b"outrun", false);

    assert_eq!(next(&mut socket).await, closed(LiveViewClose::Busy));
    assert_eq!(setup.hooked.rights_reads() - before, 3);
}

/// A read of the rights that began before a revoke and ends after its answer:
/// it says the right is still there. It may pass what was made before it alone.
async fn a_read_from_before_the_revoke(options: SqliteConnectOptions, gap: Duration) {
    let setup = setup_with_gap(options, gap).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, by, bot).await;
    setup.view_begins(&stream, bot, b"begins");
    assert_eq!(next(&mut socket).await, message(b"begins"));

    let mut held = setup.hooked.hold_next_rights_read();
    commit_anything(&setup).await;
    held.read(PATIENCE).await;
    setup.revoke(watched.account, by.id).await;
    setup.view_sends(&stream, bot, b"late", false);
    sleep(Duration::from_millis(60)).await;
    held.release();

    assert_eq!(next(&mut socket).await, closed(LiveViewClose::NotAllowed));
}

#[sqlx::test(migrations = false)]
async fn a_slow_read_from_before_a_revoke_is_made_again(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_read_from_before_the_revoke(options, Duration::from_millis(50)).await;
}

#[sqlx::test(migrations = false)]
async fn a_read_from_before_a_revoke_passes_nothing_sent_behind_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    a_read_from_before_the_revoke(options, PATIENCE).await;
}

/// The frame comes first, and then what it's judged on. A socket that read the
/// rights when it woke, and only then looked what there is to send, would send
/// here what came behind the answer.
#[sqlx::test(migrations = false)]
async fn a_wake_with_nothing_to_send_judges_nothing_that_comes_later(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    // The check beside the frames comes once, behind the first commit.
    let setup = setup_with_gap(options, PATIENCE).await;
    let watched = watched(&setup).await;
    let (bot, by) = (watched.bot, &watched.manager);
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, by, bot).await;
    setup.view_begins(&stream, bot, b"begins");
    assert_eq!(next(&mut socket).await, message(b"begins"));
    commit_anything(&setup).await;
    setup.view_sends(&stream, bot, b"goes on", false);
    assert_eq!(next(&mut socket).await, message(b"goes on"));

    let held = setup.hooked.hold_next_rights_read();
    commit_anything(&setup).await;
    // It wakes the socket, and there's nothing new to say.
    setup.view_stands(&stream, bot, false, ViewLacks::Unreadable);
    setup.view_stands(&stream, bot, false, ViewLacks::Nothing);
    sleep(Duration::from_millis(60)).await;
    setup.revoke(watched.account, by.id).await;
    setup.view_sends(&stream, bot, b"late", false);
    sleep(Duration::from_millis(60)).await;
    held.release();

    assert_eq!(next(&mut socket).await, closed(LiveViewClose::NotAllowed));
}

/// What can't be judged isn't shown.
#[sqlx::test(migrations = false)]
async fn a_view_whose_rights_or_session_cant_be_read_ends_as_busy(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let (mut rights, mut session) = (
        watching(&setup, &served, &watched.manager, bot).await,
        watching(&setup, &served, &watched.admin, bot).await,
    );

    setup.hooked.fail_rights_reads();
    commit_anything(&setup).await;
    setup.view_begins(&stream, bot, b"unjudged");
    let without_rights = next(&mut rights).await;
    let _ends_too = next(&mut session).await;
    setup.hooked.answer_rights_reads();
    session = watching(&setup, &served, &watched.admin, bot).await;
    setup.hooked.fail_socket_checks();
    commit_anything(&setup).await;
    let without_a_session = next(&mut session).await;

    assert_eq!(without_rights, closed(LiveViewClose::Busy));
    assert_eq!(without_a_session, closed(LiveViewClose::Busy));
}

/// A stop doesn't wait for a check that hangs.
#[sqlx::test(migrations = false)]
async fn a_stopped_view_whose_session_check_hangs_says_1001_at_once(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;
    setup.hooked.hang_socket_checks();
    commit_anything(&setup).await;
    setup.hooked.until_a_socket_check_hangs(PATIENCE).await;

    let (end, stopped) = tokio::join!(
        next(&mut socket),
        timeout(
            Duration::from_secs(2),
            setup.live_events.sockets().shutdown()
        )
    );

    assert_eq!(end, closed(LiveViewClose::ShuttingDown));
    assert!(stopped.is_ok());
}

/// Whoever isn't touched by a commit isn't asked for a thing and reads nothing
/// of it: their view goes on.
#[sqlx::test(migrations = false)]
async fn a_commit_that_changes_nothing_ends_no_view(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let Watched { bot, manager, .. } = watched(&setup).await;
    let manager: Person = manager;
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &manager, bot).await;
    let checked = setup.hooked.socket_checks();

    commit_anything(&setup).await;
    setup
        .hooked
        .until_socket_checks(checked + 1, PATIENCE)
        .await;
    setup.view_begins(&stream, bot, b"goes on");

    assert_eq!(next(&mut socket).await, message(b"goes on"));
}
