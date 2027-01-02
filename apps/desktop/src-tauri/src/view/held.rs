//! One live view as its task and the page's acts share it.

use core::future::Future;
use core::pin::pin;
use std::collections::VecDeque;
use std::sync::Arc;

use fleet_api_types::app::{LiveViewEnd, LiveViewNews};
use fleet_client::{LiveView, SessionStore, ViewEnd, ViewUpdate};
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};

use super::{LEASE, LiveViewAnswer, QUIET, WAITING_MAX, ended};
use crate::live::whole_secs;

/// Where a view's updates come from: fleet-client's [`LiveView`], or a test's
/// own. Every method means what it does there, cancel-safety included.
pub(crate) trait Source: Send + 'static {
    fn recv(&mut self) -> impl Future<Output = Result<ViewUpdate, ViewEnd>> + Send;
    fn ask_for_picture(&mut self);
    fn session_ended(&mut self) -> impl Future<Output = ()> + Send;
    fn close(self) -> impl Future<Output = ()> + Send;
}

impl<S: SessionStore> Source for LiveView<S> {
    async fn recv(&mut self) -> Result<ViewUpdate, ViewEnd> {
        Self::recv(self).await
    }

    fn ask_for_picture(&mut self) {
        Self::ask_for_picture(self);
    }

    async fn session_ended(&mut self) {
        Self::session_ended(self).await;
    }

    async fn close(self) {
        let _end = Self::close(self).await;
    }
}

/// A view: its number, and what its task and the page's acts tell each other.
#[derive(Debug)]
pub(crate) struct Held {
    number: u32,
    state: watch::Sender<State>,
}

#[derive(Debug)]
struct State {
    /// What the page hasn't taken: [`WAITING_MAX`] at most.
    waiting: VecDeque<ViewUpdate>,
    /// How the view is over, once it is. The first end stands.
    over: Option<LiveViewNews>,
    /// The page asked for a new picture, and the task hasn't seen it.
    picture: bool,
    /// How many `next` wait now.
    asking: u32,
    /// When the last of them ended, or the view opened.
    asked_at: Instant,
    /// What the page was told of its window's sight last.
    shown: bool,
}

impl State {
    /// Until when somebody has to ask; `None` while somebody does.
    fn lease(&self) -> Option<Instant> {
        (self.asking == 0).then(|| self.asked_at + LEASE)
    }

    /// Ends the view as `news`, unless it's over. What waits is dropped.
    fn end(&mut self, news: LiveViewNews) -> bool {
        if self.over.is_some() {
            return false;
        }
        self.over = Some(news);
        self.waiting.clear();
        true
    }

    /// Ends the view if nobody asked for too long.
    fn end_if_idle(&mut self) -> bool {
        self.lease().is_some_and(|until| until <= Instant::now())
            && self.end(ended(LiveViewEnd::Idle))
    }
}

/// A `next` that waits: the view lives on as long as it does.
struct Asking<'a>(&'a Held);

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.0.state.send_modify(|state| {
            state.asking = state.asking.saturating_sub(1);
            state.asked_at = Instant::now();
        });
    }
}

/// What the task does next.
enum Turn {
    /// The view is over.
    Over,
    /// Read the next update, and until when somebody has to ask.
    Read(Option<Instant>),
    /// Wait for room, and until when somebody has to ask.
    Wait(Option<Instant>),
}

impl Held {
    pub(crate) fn new(number: u32) -> Self {
        Self {
            number,
            state: watch::Sender::new(State {
                waiting: VecDeque::new(),
                over: None,
                picture: false,
                asking: 0,
                asked_at: Instant::now(),
                shown: true,
            }),
        }
    }

    pub(crate) const fn number(&self) -> u32 {
        self.number
    }

    /// The view opened: its lease begins. If it's over already, how.
    pub(crate) fn opened(&self) -> Option<LiveViewNews> {
        let mut over = None;
        self.state.send_modify(|state| {
            state.asked_at = Instant::now();
            over.clone_from(&state.over);
        });
        over
    }

    /// Ends the view as `news`, unless it's over already.
    pub(crate) fn end(&self, news: LiveViewNews) {
        self.state.send_if_modified(|state| state.end(news));
    }

    /// Waits until the view is over: how. Cancel-safe.
    pub(crate) async fn over(&self) -> LiveViewNews {
        let mut changes = self.state.subscribe();
        // It fails only once the sender is gone, which `self` holds.
        changes
            .wait_for(|state| state.over.is_some())
            .await
            .ok()
            .and_then(|state| state.over.clone())
            .unwrap_or(ended(LiveViewEnd::Failed))
    }

    pub(crate) fn ask_for_picture(&self) {
        self.state.send_modify(|state| state.picture = true);
    }

    /// The next answer for the page, [`QUIET`] from now at the latest. The
    /// window's sight is `shown`'s.
    pub(crate) async fn next(&self, mut shown: watch::Receiver<bool>) -> LiveViewAnswer {
        let _asking = self.asks();
        let mut changes = self.state.subscribe();
        let until = Instant::now() + QUIET;
        loop {
            changes.mark_unchanged();
            let in_sight = *shown.borrow_and_update();
            if let Some(answer) = self.take(in_sight) {
                return answer;
            }
            // Each only waits, so a dropped one loses nothing. Neither
            // sender goes before this view does.
            tokio::select! {
                _ = changes.changed() => {}
                _ = shown.changed() => {}
                () = sleep_until(until) => return LiveViewAnswer::News(LiveViewNews::Quiet),
            }
        }
    }

    /// Notes that somebody asks, unless it comes too late.
    fn asks(&self) -> Asking<'_> {
        self.state.send_modify(|state| {
            state.end_if_idle();
            state.asking = state.asking.saturating_add(1);
        });
        Asking(self)
    }

    /// What there is to say now: the end before all else, then the window's
    /// sight, then what waits.
    fn take(&self, in_sight: bool) -> Option<LiveViewAnswer> {
        let mut answer = None;
        self.state.send_if_modified(|state| {
            if let Some(over) = &state.over {
                answer = Some(LiveViewAnswer::News(over.clone()));
                return false;
            }
            if state.shown != in_sight {
                state.shown = in_sight;
                answer = Some(LiveViewAnswer::News(LiveViewNews::Window {
                    shown: in_sight,
                }));
                return false;
            }
            answer = state.waiting.pop_front().map(answer_of);
            answer.is_some()
        });
        answer
    }

    /// What the task does now; it takes the ask for a picture along.
    fn turn(&self) -> (Turn, bool) {
        let mut turn = (Turn::Over, false);
        // The task's own look, which is no news to anybody.
        self.state.send_if_modified(|state| {
            if state.over.is_none() {
                let lease = state.lease();
                turn = if state.waiting.len() < WAITING_MAX {
                    (Turn::Read(lease), core::mem::take(&mut state.picture))
                } else {
                    (Turn::Wait(lease), false)
                };
            }
            false
        });
        turn
    }

    /// `update`, for the page to take, or the end it was.
    fn put(&self, update: Result<ViewUpdate, ViewEnd>) {
        self.state.send_if_modified(|state| match update {
            Ok(_) if state.over.is_some() => false,
            Ok(update) => {
                state.waiting.push_back(update);
                true
            }
            Err(end) => state.end(news_of(end)),
        });
    }

    fn end_if_idle(&self) {
        self.state.send_if_modified(State::end_if_idle);
    }

    #[cfg(test)]
    pub(crate) fn is_over(&self) -> bool {
        self.state.borrow().over.is_some()
    }

    /// How many updates wait.
    #[cfg(test)]
    pub(crate) fn waiting(&self) -> usize {
        self.state.borrow().waiting.len()
    }
}

/// The view's task: reads `source` into `held` while there's room, and closes
/// it once the view is over.
pub(crate) async fn forward(mut source: impl Source, held: Arc<Held>) {
    let mut changes = held.state.subscribe();
    loop {
        changes.mark_unchanged();
        let (turn, picture) = held.turn();
        if picture {
            source.ask_for_picture();
        }
        let (room, lease) = match turn {
            Turn::Over => break,
            Turn::Read(lease) => (true, lease),
            Turn::Wait(lease) => (false, lease),
        };
        let next = async {
            if !room {
                source.session_ended().await;
                // So this doesn't read, and only says that end.
            }
            source.recv().await
        };
        let idle = async {
            match lease {
                Some(until) => sleep_until(until).await,
                None => core::future::pending().await,
            }
        };
        let next = pin!(next);
        // All of them are cancel-safe, `recv` and `session_ended` by their
        // own word. An end goes first, then the lease, then the next update.
        tokio::select! {
            biased;
            _ = changes.changed() => {}
            () = idle => held.end_if_idle(),
            update = next => held.put(update),
        }
    }
    source.close().await;
}

/// `update` as the page gets it.
fn answer_of(update: ViewUpdate) -> LiveViewAnswer {
    LiveViewAnswer::News(match update {
        ViewUpdate::Message(message) => return LiveViewAnswer::Message(message),
        ViewUpdate::Status(status) => LiveViewNews::Status { status },
        ViewUpdate::Reconnecting { retry_in } => LiveViewNews::Reconnecting {
            retry_in_secs: whole_secs(retry_in),
        },
    })
}

/// `end` as the page gets it.
fn news_of(end: ViewEnd) -> LiveViewNews {
    ended(match end {
        ViewEnd::Refused(why) => return LiveViewNews::Refused { why },
        ViewEnd::Closed => LiveViewEnd::Closed,
        ViewEnd::NoSession => LiveViewEnd::SignedOut,
        ViewEnd::TakenOver => LiveViewEnd::TakenOver,
        ViewEnd::NotAllowed => LiveViewEnd::NotAllowed,
        ViewEnd::TooSlow => LiveViewEnd::TooSlow,
        ViewEnd::Failed => LiveViewEnd::Failed,
    })
}
