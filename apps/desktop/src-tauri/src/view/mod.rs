//! A bot's live view in the app (Plan.md P18.9; ADR-0081): the `live_view`
//! command's four acts over fleet-client's
//! [`LiveView`](fleet_client::LiveView).
//!
//! - **The page asks, nothing is sent to it.** A task of the view's own reads
//!   the socket into at most [`WAITING_MAX`] updates, and `next` takes one.
//!   With that many waiting it stops reading, and the server lets a view go
//!   that reads too slowly. So nothing grows behind a page that's busy.
//! - **One view at a time.** It has its place from before its request goes
//!   out, so whatever ends a view ends one that's still opening too: what its
//!   request then answers opens nothing.
//! - **What ends it:** the page's `close`; another `open`; a sign-out, here at
//!   once and in fleet-client for a session that ended otherwise; a switch of
//!   the server, which waits for the task's end and leaves the view alone
//!   where the profile stays the same; the window's end; the server; and
//!   nobody asking for [`LEASE`], as after a page that hung, a reload or the
//!   PC's sleep. An end drops what waits and is the answer to every later
//!   `next`.
//! - **A window out of sight ends nothing:** `next` says so once, and the page
//!   decides, which may not ask that of the window itself.
//! - **It holds no guard of the connection's** but for its opening request, so
//!   it never holds a switch up.
//! - **What crosses** is the form's messages and [`LiveViewNews`]: never a
//!   ticket or a token, which fleet-client keeps to itself.

mod held;
mod window;

use core::time::Duration;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fleet_api_types::app::{CommandError, LiveViewAct, LiveViewEnd, LiveViewNews};
use fleet_api_types::{BotId, app};
use fleet_client::{ViewMessage, ViewOpening};
use tauri::ipc::{InvokeResponseBody, IpcResponse};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::timeout;

use self::held::{Held, Source, forward};
pub(crate) use self::window::on_window_event;
use crate::error;
use crate::keychain::StoreFactory;
use crate::state::AppState;

/// How many updates wait for the page at most.
pub const WAITING_MAX: usize = 8;
/// How long `next` waits for something to say.
pub const QUIET: Duration = Duration::from_secs(10);
/// How long a view lives without anybody asking for its updates.
pub const LEASE: Duration = Duration::from_secs(30);
/// How long a view's task gets to end: more than its socket's own close takes
/// at most ([`CLOSE_TIMEOUT`](fleet_client::events::CLOSE_TIMEOUT)).
const LEAVE: Duration = Duration::from_millis(1500);

/// What an act answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveViewAnswer {
    /// A message of the form, as raw bytes.
    Message(ViewMessage),
    /// Anything else, as JSON.
    News(LiveViewNews),
}

impl IpcResponse for LiveViewAnswer {
    fn body(self) -> tauri::Result<InvokeResponseBody> {
        Ok(match self {
            Self::Message(message) => InvokeResponseBody::Raw(message.into_bytes()),
            Self::News(news) => InvokeResponseBody::Json(serde_json::to_string(&news)?),
        })
    }
}

/// The app's one live view, and whether its window can be seen.
#[derive(Debug)]
pub(crate) struct Views {
    /// Its guard is held only to read or replace it, never across an
    /// `.await`.
    slot: Mutex<Slot>,
    shown: watch::Sender<bool>,
}

/// The newest view, open, opening or over.
#[derive(Debug, Default)]
struct Slot {
    /// The last number handed out.
    issued: u32,
    current: Option<Current>,
}

/// A view and its task, which ends with it at the latest.
#[derive(Debug)]
struct Current {
    held: Arc<Held>,
    task: JoinSet<()>,
}

impl Default for Views {
    fn default() -> Self {
        Self {
            slot: Mutex::default(),
            shown: watch::Sender::new(true),
        }
    }
}

impl Views {
    /// A new view, which hasn't opened yet, in the place of the older one:
    /// that one is over and its task has ended, once this answers.
    async fn begin(&self) -> Arc<Held> {
        let (held, older) = {
            let mut slot = self.slot();
            // 2^32 views before one is used again.
            slot.issued = slot.issued.wrapping_add(1);
            let held = Arc::new(Held::new(slot.issued));
            let current = Current {
                held: Arc::clone(&held),
                task: JoinSet::new(),
            };
            (held, slot.current.replace(current))
        };
        if let Some(Current { held: older, task }) = older {
            older.end(ended(LiveViewEnd::Closed));
            finished(task).await;
        }
        held
    }

    /// Starts `held`'s task over `source`, unless it's over by now: then
    /// `source` is dropped as it is, and this is how it ended.
    fn start(&self, held: &Arc<Held>, source: impl Source) -> LiveViewNews {
        let mut slot = self.slot();
        if let Some(over) = held.opened() {
            return over;
        }
        // Whoever takes a view's place ends it first.
        let Some(current) = slot
            .current
            .as_mut()
            .filter(|current| Arc::ptr_eq(&current.held, held))
        else {
            return ended(LiveViewEnd::Closed);
        };
        current.task.spawn(forward(source, Arc::clone(held)));
        LiveViewNews::Opened {
            view: held.number(),
        }
    }

    /// Forgets `held`, which never opened: the page doesn't know its number.
    fn forget(&self, held: &Arc<Held>) {
        let mut slot = self.slot();
        if slot
            .current
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(&current.held, held))
        {
            slot.current = None;
        }
    }

    /// View `number`, if it's still the newest.
    fn current(&self, number: u32) -> Option<Arc<Held>> {
        self.slot()
            .current
            .as_ref()
            .filter(|current| current.held.number() == number)
            .map(|current| Arc::clone(&current.held))
    }

    /// Ends the view, if there's one, as `why`. Its task closes the socket.
    pub(crate) fn end(&self, why: LiveViewEnd) {
        if let Some(current) = &self.slot().current {
            current.held.end(ended(why));
        }
    }

    /// Ends the view as `why`, and waits until its socket and its task are
    /// gone.
    pub(crate) async fn end_and_wait(&self, why: LiveViewEnd) {
        let task = self.slot().current.as_mut().map(|current| {
            current.held.end(ended(why));
            core::mem::take(&mut current.task)
        });
        if let Some(task) = task {
            finished(task).await;
        }
    }

    /// The window can be seen from now on, or not.
    pub(crate) fn show(&self, shown: bool) {
        self.shown
            .send_if_modified(|now| core::mem::replace(now, shown) != shown);
    }

    /// The slot's guard. A poisoned lock still holds a whole slot: nothing
    /// under it can panic between two of its writes.
    fn slot(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A view that's opening.
    #[cfg(test)]
    pub(crate) async fn begin_for_test(&self) {
        let _held = self.begin().await;
    }

    /// Whether the newest view is over, if there's one.
    #[cfg(test)]
    pub(crate) fn newest_is_over(&self) -> Option<bool> {
        let slot = self.slot();
        slot.current.as_ref().map(|current| current.held.is_over())
    }

    /// How many tasks of views are running.
    #[cfg(test)]
    fn tasks(&self) -> usize {
        let mut slot = self.slot();
        slot.current.as_mut().map_or(0, |current| {
            while current.task.try_join_next().is_some() {}
            current.task.len()
        })
    }
}

/// Waits for `task`'s end, [`LEAVE`] at most, then cuts it off.
async fn finished(mut task: JoinSet<()>) {
    let _ = timeout(LEAVE, task.join_next()).await;
}

const fn ended(why: LiveViewEnd) -> LiveViewNews {
    LiveViewNews::Ended { why }
}

impl<F: StoreFactory> AppState<F> {
    /// The `live_view` command; see the [module docs](self). A view's number
    /// that isn't the newest's is over as `closed`.
    ///
    /// # Errors
    /// Only `open` fails: `no_server`, `no_session`, or its request's own
    /// error, as `api` the server's 403, 404 or 429.
    pub async fn live_view(&self, act: LiveViewAct) -> Result<LiveViewAnswer, CommandError> {
        let news = match act {
            LiveViewAct::Open(app::LiveViewOpening { bot_id, take_over }) => {
                self.open_live_view(bot_id, take_over).await?
            }
            LiveViewAct::Next(app::LiveViewNumber { view }) => {
                return Ok(match self.view.current(view) {
                    Some(held) => held.next(self.view.shown.subscribe()).await,
                    None => LiveViewAnswer::News(ended(LiveViewEnd::Closed)),
                });
            }
            LiveViewAct::Picture(app::LiveViewNumber { view }) => {
                if let Some(held) = self.view.current(view) {
                    held.ask_for_picture();
                }
                LiveViewNews::Done
            }
            LiveViewAct::Close(app::LiveViewNumber { view }) => {
                if let Some(held) = self.view.current(view) {
                    held.end(ended(LiveViewEnd::Closed));
                }
                LiveViewNews::Done
            }
        };
        Ok(LiveViewAnswer::News(news))
    }

    async fn open_live_view(
        &self,
        bot: BotId,
        take_over: bool,
    ) -> Result<LiveViewNews, CommandError> {
        let held = self.view.begin().await;
        let asking = async {
            let conn = self.conn.read().await;
            conn.client()?
                .open_live_view(bot, take_over)
                .await
                .map_err(error::client)
        };
        // Both may be dropped: `over` only looks, and fleet-client takes a
        // dropped request as one whose answer nobody needs.
        let opening = tokio::select! {
            biased;
            over = held.over() => return Ok(over),
            opening = asking => opening,
        };
        match opening {
            Ok(ViewOpening::Opened(view)) => Ok(self.view.start(&held, view)),
            Ok(ViewOpening::Refused(why)) => {
                self.view.forget(&held);
                Ok(LiveViewNews::Refused { why })
            }
            Err(error) => {
                self.view.forget(&held);
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests;
