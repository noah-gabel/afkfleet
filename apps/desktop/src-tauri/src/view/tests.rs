//! The view's rules over a source of the test's own, on paused time. What
//! the acts do over a real socket is in `tests/bridge/view.rs`.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use fleet_api_types::Open;
use fleet_api_types::live_view::{LiveViewLacks, LiveViewRefusal, LiveViewStatus};
use fleet_client::{ViewEnd, ViewUpdate};
use rstest::rstest;
use tauri::WindowEvent;
use tokio::sync::{Notify, mpsc};
use tokio::time::{Instant, sleep};

use super::window::Sight;
use super::*;

/// What a test sees and steers of its source.
#[derive(Default)]
struct Seen {
    reads: AtomicUsize,
    pictures: AtomicUsize,
    session_over: AtomicBool,
    session: Notify,
    closed: Mutex<Option<Instant>>,
}

impl Seen {
    fn end_session(&self) {
        self.session_over.store(true, Ordering::SeqCst);
        self.session.notify_waiters();
    }

    fn closed(&self) -> Option<Instant> {
        *self.closed.lock().unwrap()
    }
}

/// A source whose updates the test sends. Dropped without a close, it would
/// stay open for the test.
struct Scripted {
    updates: mpsc::Receiver<Result<ViewUpdate, ViewEnd>>,
    seen: Arc<Seen>,
}

impl Source for Scripted {
    async fn recv(&mut self) -> Result<ViewUpdate, ViewEnd> {
        if self.seen.session_over.load(Ordering::SeqCst) {
            return Err(ViewEnd::NoSession);
        }
        match self.updates.recv().await {
            Some(update) => {
                self.seen.reads.fetch_add(1, Ordering::SeqCst);
                update
            }
            None => core::future::pending().await,
        }
    }

    fn ask_for_picture(&mut self) {
        self.seen.pictures.fetch_add(1, Ordering::SeqCst);
    }

    async fn session_ended(&mut self) {
        while !self.seen.session_over.load(Ordering::SeqCst) {
            self.seen.session.notified().await;
        }
    }

    async fn close(self) {
        *self.seen.closed.lock().unwrap() = Some(Instant::now());
    }
}

/// An open view: how its updates are sent, and what its source saw.
struct Opened {
    held: Arc<Held>,
    updates: mpsc::Sender<Result<ViewUpdate, ViewEnd>>,
    seen: Arc<Seen>,
}

impl Opened {
    fn send(&self, update: ViewUpdate) {
        self.updates.try_send(Ok(update)).unwrap();
    }

    fn end(&self, end: ViewEnd) {
        self.updates.try_send(Err(end)).unwrap();
    }
}

async fn open(views: &Views) -> Opened {
    let held = views.begin().await;
    let (updates, received) = mpsc::channel(16);
    let seen = Arc::new(Seen::default());
    let source = Scripted {
        updates: received,
        seen: Arc::clone(&seen),
    };
    let news = views.start(&held, source);
    assert_eq!(
        news,
        LiveViewNews::Opened {
            view: held.number()
        }
    );
    Opened {
        held,
        updates,
        seen,
    }
}

async fn next(views: &Views, opened: &Opened) -> LiveViewNews {
    match opened.held.next(views.shown.subscribe()).await {
        LiveViewAnswer::News(news) => news,
        LiveViewAnswer::Message(message) => panic!("a message: {message:?}"),
    }
}

/// An update that says which it is.
const fn reconnecting(secs: u64) -> ViewUpdate {
    ViewUpdate::Reconnecting {
        retry_in: Duration::from_secs(secs),
    }
}

/// Lets every task go as far as it can.
async fn settle() {
    sleep(Duration::from_millis(1)).await;
}

#[tokio::test(start_paused = true)]
async fn updates_come_in_order_and_then_it_says_that_nothing_came() {
    let views = Views::default();
    let view = open(&views).await;
    let status = LiveViewStatus {
        no_picture: true,
        lacks: LiveViewLacks::Nothing.into(),
    };
    view.send(ViewUpdate::Status(status.clone()));
    view.send(ViewUpdate::Reconnecting {
        retry_in: Duration::from_millis(1200),
    });

    let first = next(&views, &view).await;
    let second = next(&views, &view).await;
    let since = Instant::now();
    let third = next(&views, &view).await;

    assert_eq!(first, LiveViewNews::Status { status });
    assert_eq!(second, LiveViewNews::Reconnecting { retry_in_secs: 2 });
    assert_eq!(third, LiveViewNews::Quiet);
    assert_eq!(since.elapsed(), QUIET);
}

#[tokio::test(start_paused = true)]
async fn a_next_that_waits_gets_an_update_as_it_comes() {
    let views = Views::default();
    let view = open(&views).await;
    let since = Instant::now();

    let sending = async {
        sleep(Duration::from_secs(3)).await;
        view.send(reconnecting(1));
    };
    let ((), news) = tokio::join!(sending, next(&views, &view));

    assert_eq!(news, LiveViewNews::Reconnecting { retry_in_secs: 1 });
    assert_eq!(since.elapsed(), Duration::from_secs(3));
}

#[tokio::test(start_paused = true)]
async fn eight_updates_wait_and_the_ninth_stays_unread_until_there_is_room() {
    let views = Views::default();
    let view = open(&views).await;
    for secs in 1..=10 {
        view.send(reconnecting(secs));
    }
    settle().await;
    let full = (view.held.waiting(), view.seen.reads.load(Ordering::SeqCst));

    let first = next(&views, &view).await;
    settle().await;
    let again = (view.held.waiting(), view.seen.reads.load(Ordering::SeqCst));
    let mut rest = Vec::new();
    for _ in 2..=10 {
        rest.push(next(&views, &view).await);
    }

    assert_eq!(full, (WAITING_MAX, WAITING_MAX));
    assert_eq!(first, LiveViewNews::Reconnecting { retry_in_secs: 1 });
    assert_eq!(again, (WAITING_MAX, WAITING_MAX + 1));
    assert_eq!(
        rest,
        (2..=10)
            .map(|retry_in_secs| LiveViewNews::Reconnecting { retry_in_secs })
            .collect::<Vec<_>>(),
        "none is lost"
    );
}

/// The session's end reaches a view that has no room to read.
#[tokio::test(start_paused = true)]
async fn a_full_view_still_ends_with_its_session() {
    let views = Views::default();
    let view = open(&views).await;
    for secs in 1..=9 {
        view.send(reconnecting(secs));
    }
    settle().await;

    view.seen.end_session();
    settle().await;

    assert_eq!(next(&views, &view).await, ended(LiveViewEnd::SignedOut));
    assert_eq!(view.held.waiting(), 0);
    assert!(view.seen.closed().is_some());
    assert_eq!(views.tasks(), 0);
}

#[rstest]
#[case::closed(ViewEnd::Closed, ended(LiveViewEnd::Closed))]
#[case::no_session(ViewEnd::NoSession, ended(LiveViewEnd::SignedOut))]
#[case::taken_over(ViewEnd::TakenOver, ended(LiveViewEnd::TakenOver))]
#[case::not_allowed(ViewEnd::NotAllowed, ended(LiveViewEnd::NotAllowed))]
#[case::too_slow(ViewEnd::TooSlow, ended(LiveViewEnd::TooSlow))]
#[case::failed(ViewEnd::Failed, ended(LiveViewEnd::Failed))]
#[case::refused(
    ViewEnd::Refused(LiveViewRefusal::MachineFull.into()),
    LiveViewNews::Refused { why: LiveViewRefusal::MachineFull.into() }
)]
#[case::refused_by_a_newer_server(
    ViewEnd::Refused(Open::recorded("asleep")),
    LiveViewNews::Refused { why: Open::recorded("asleep") }
)]
#[tokio::test(start_paused = true)]
async fn an_end_goes_before_what_waits_and_stays(#[case] end: ViewEnd, #[case] news: LiveViewNews) {
    let views = Views::default();
    let view = open(&views).await;
    view.send(reconnecting(1));
    view.end(end);
    settle().await;

    assert_eq!(next(&views, &view).await, news);
    views.end(LiveViewEnd::SignedOut);
    assert_eq!(next(&views, &view).await, news, "the first end stands");
    assert!(view.seen.closed().is_some());
    assert_eq!(views.tasks(), 0);
}

#[tokio::test(start_paused = true)]
async fn another_view_ends_the_one_before_it_first() {
    let views = Views::default();
    let first = open(&views).await;
    first.send(reconnecting(1));
    settle().await;

    let second = open(&views).await;

    assert!(
        first.seen.closed().is_some(),
        "closed before the second opens"
    );
    assert_eq!(next(&views, &first).await, ended(LiveViewEnd::Closed));
    assert_ne!(first.held.number(), second.held.number());
    assert!(views.current(first.held.number()).is_none());
    assert!(views.current(second.held.number()).is_some());
    assert!(second.seen.closed().is_none());
    assert_eq!(views.tasks(), 1);
}

/// What its request answers later opens nothing.
#[rstest]
#[case::signed_out(LiveViewEnd::SignedOut)]
#[case::the_windows_end(LiveViewEnd::Closed)]
#[tokio::test(start_paused = true)]
async fn a_view_that_ends_while_it_opens_never_opens(#[case] why: LiveViewEnd) {
    let views = Views::default();
    let held = views.begin().await;
    let (_updates, received) = mpsc::channel(16);
    let seen = Arc::new(Seen::default());

    views.end(why);
    let over = held.over().await;
    let news = views.start(
        &held,
        Scripted {
            updates: received,
            seen: Arc::clone(&seen),
        },
    );

    assert_eq!(over, ended(why));
    assert_eq!(news, ended(why));
    assert_eq!(Arc::strong_count(&seen), 1, "the source was dropped");
    assert_eq!(views.tasks(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_switch_waits_until_the_views_socket_and_task_are_gone() {
    let views = Views::default();
    let view = open(&views).await;

    views.end_and_wait(LiveViewEnd::SignedOut).await;

    assert!(view.seen.closed().is_some());
    assert_eq!(views.tasks(), 0);
    assert_eq!(next(&views, &view).await, ended(LiveViewEnd::SignedOut));
}

/// A view that opens holds the connection, for which a switch waits.
#[tokio::test(start_paused = true)]
async fn nothing_opens_while_a_switch_runs_and_an_open_view_goes_on() {
    let views = Views::default();
    let open = open(&views).await;

    views.begin_switch();
    settle().await;
    let still_open = open.held.opened();
    views.end_switch();
    let before = views.begin().await;
    views.begin_switch();
    views.begin_switch();
    let during = views.begin().await;
    views.end_switch();
    let during_the_other = views.begin().await;
    views.end_switch();
    let after = views.begin().await;

    assert_eq!(still_open, None);
    assert_eq!(before.opened(), Some(ended(LiveViewEnd::Closed)));
    assert_eq!(during.opened(), Some(ended(LiveViewEnd::Closed)));
    assert_eq!(during_the_other.opened(), Some(ended(LiveViewEnd::Closed)));
    assert_eq!(after.opened(), None);
}

/// From the switch's guard to the command: during it the page's `open` is
/// over before it looks at the connection, where it would find no server.
#[tokio::test(start_paused = true)]
async fn an_open_during_a_switch_never_asks_for_the_connection() {
    let dir = tempfile::tempdir().unwrap();
    let state = AppState::load(
        dir.path().join(crate::profile::PROFILE_FILE),
        crate::keychain::KeychainFactory::new(
            keyring_core::mock::Store::new().unwrap(),
            "io.example.test",
        ),
        Arc::new(crate::ShellOpener),
    );
    let open = || {
        LiveViewAct::Open(app::LiveViewOpening {
            bot_id: "01900000-0000-7000-8000-000000000001".parse().unwrap(),
            take_over: false,
        })
    };

    let switching = state.begin_switch();
    // As the switch does: its guard, which a view would hold up.
    let exclusive = state.conn.write().await;
    let during = timeout(Duration::from_secs(1), state.live_view(open())).await;
    drop(exclusive);
    drop(switching);
    let after = state.live_view(open()).await;

    assert_eq!(
        during.unwrap().unwrap(),
        LiveViewAnswer::News(ended(LiveViewEnd::Closed))
    );
    assert_eq!(
        after.unwrap_err().code,
        fleet_api_types::app::CommandErrorCode::NoServer
    );
}

#[tokio::test(start_paused = true)]
async fn ending_without_a_view_does_nothing() {
    let views = Views::default();

    views.end(LiveViewEnd::SignedOut);
    views.end_and_wait(LiveViewEnd::SignedOut).await;

    assert_eq!(views.tasks(), 0);
}

/// The PC slept between two `next`, or the page hung.
#[tokio::test(start_paused = true)]
async fn a_view_nobody_asked_for_an_hour_closed_its_socket_after_30_s_and_says_idle() {
    let views = Views::default();
    let view = open(&views).await;
    view.send(reconnecting(1));
    let first = next(&views, &view).await;
    let asked = Instant::now();

    sleep(Duration::from_hours(1)).await;
    let closed = view.seen.closed();
    let tasks = views.tasks();

    assert_eq!(first, LiveViewNews::Reconnecting { retry_in_secs: 1 });
    assert_eq!(closed.map(|at| at - asked), Some(LEASE));
    assert_eq!(tasks, 0);
    assert_eq!(next(&views, &view).await, ended(LiveViewEnd::Idle));
}

/// The PC wakes up, and the page asks before the task has looked at the time.
#[tokio::test(start_paused = true)]
async fn a_next_that_comes_too_late_is_told_so_even_before_the_task_noticed() {
    let views = Views::default();
    let view = open(&views).await;
    settle().await;
    view.send(reconnecting(1));

    tokio::time::advance(Duration::from_hours(1)).await;
    let news = next(&views, &view).await;
    settle().await;

    assert_eq!(news, ended(LiveViewEnd::Idle));
    assert!(view.seen.closed().is_some());
}

#[tokio::test(start_paused = true)]
async fn a_next_just_in_time_keeps_the_view_and_one_that_waits_does_so_too() {
    let views = Views::default();
    let view = open(&views).await;

    for _ in 0..4 {
        sleep(LEASE.checked_sub(Duration::from_millis(1)).unwrap()).await;
        assert_eq!(next(&views, &view).await, LiveViewNews::Quiet);
    }

    assert!(view.seen.closed().is_none());
    assert_eq!(views.tasks(), 1);
}

/// A view whose page never asked at all: it was reloaded as it opened.
#[tokio::test(start_paused = true)]
async fn a_view_nobody_ever_asked_ends_after_its_lease() {
    let views = Views::default();
    let view = open(&views).await;
    let opened = Instant::now();

    sleep(LEASE * 2).await;

    assert_eq!(view.seen.closed().map(|at| at - opened), Some(LEASE));
}

#[tokio::test(start_paused = true)]
async fn an_ask_for_a_picture_reaches_the_socket_once_there_is_room() {
    let views = Views::default();
    let view = open(&views).await;
    view.held.ask_for_picture();
    settle().await;
    let at_once = view.seen.pictures.load(Ordering::SeqCst);
    for secs in 1..=8 {
        view.send(reconnecting(secs));
    }
    settle().await;

    view.held.ask_for_picture();
    settle().await;
    let full = view.seen.pictures.load(Ordering::SeqCst);
    let _ = next(&views, &view).await;
    settle().await;

    assert_eq!(at_once, 1);
    assert_eq!(full, 1, "nothing is read that would carry it out");
    assert_eq!(view.seen.pictures.load(Ordering::SeqCst), 2);
}

/// A window of which the test says whether it's minimized.
struct FakeWindow(Option<bool>);

impl Sight for FakeWindow {
    fn is_minimized(&self) -> tauri::Result<bool> {
        self.0.ok_or(tauri::Error::WindowNotFound)
    }
}

fn resized() -> WindowEvent {
    WindowEvent::Resized(tauri::PhysicalSize::new(0, 0))
}

/// It goes on for as long as the page asks, an hour here.
#[tokio::test(start_paused = true)]
async fn a_window_out_of_sight_is_told_once_and_ends_nothing() {
    let views = Views::default();
    let view = open(&views).await;
    let hidden = FakeWindow(Some(true));
    view.send(reconnecting(1));
    settle().await;

    on_window_event(&views, &hidden, &resized());
    on_window_event(&views, &hidden, &resized());
    let told = next(&views, &view).await;
    let waiting = next(&views, &view).await;
    let since = Instant::now();
    while since.elapsed() < Duration::from_hours(1) {
        assert_eq!(next(&views, &view).await, LiveViewNews::Quiet);
    }
    let back = async {
        sleep(Duration::from_secs(1)).await;
        on_window_event(&views, &FakeWindow(Some(false)), &resized());
    };
    let ((), shown) = tokio::join!(back, next(&views, &view));

    assert_eq!(told, LiveViewNews::Window { shown: false });
    assert_eq!(waiting, LiveViewNews::Reconnecting { retry_in_secs: 1 });
    assert_eq!(shown, LiveViewNews::Window { shown: true });
    assert!(view.seen.closed().is_none());
}

#[tokio::test(start_paused = true)]
async fn a_view_that_opens_in_a_hidden_window_is_told_so_first() {
    let views = Views::default();
    on_window_event(&views, &FakeWindow(Some(true)), &resized());
    let view = open(&views).await;

    assert_eq!(
        next(&views, &view).await,
        LiveViewNews::Window { shown: false }
    );
}

#[tokio::test(start_paused = true)]
async fn a_window_that_doesnt_answer_counts_as_seen() {
    let views = Views::default();
    let view = open(&views).await;

    on_window_event(&views, &FakeWindow(None), &resized());

    assert_eq!(next(&views, &view).await, LiveViewNews::Quiet);
}

#[tokio::test(start_paused = true)]
async fn the_windows_end_ends_the_view_and_other_events_nothing() {
    let views = Views::default();
    let view = open(&views).await;
    let window = FakeWindow(Some(false));

    on_window_event(&views, &window, &WindowEvent::Focused(false));
    settle().await;
    let on = view.seen.closed().is_none();
    on_window_event(&views, &window, &WindowEvent::Destroyed);
    settle().await;

    assert!(on, "another window over it is no reason");
    assert!(view.seen.closed().is_some());
    assert_eq!(views.tasks(), 0);
    assert_eq!(next(&views, &view).await, ended(LiveViewEnd::Closed));
}

#[test]
fn a_message_crosses_as_its_bytes_and_all_else_as_json() {
    let news = LiveViewAnswer::News(LiveViewNews::Window { shown: false });

    match news.body().unwrap() {
        InvokeResponseBody::Json(json) => {
            assert_eq!(json, r#"{"news":"window","shown":false}"#);
        }
        InvokeResponseBody::Raw(_) => panic!("raw bytes"),
    }
}
