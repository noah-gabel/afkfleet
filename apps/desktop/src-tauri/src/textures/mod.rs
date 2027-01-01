//! The live view's textures on this PC (P18.9; ADR-0077, ADR-0079): where the
//! person's own Minecraft jar comes from, what's kept of it, and the packs the
//! page draws with. `fleet-textures` reads the jar; this module opens the
//! files and the one connection.
//!
//! What may happen is the user's decision of 2026-12-23:
//! - **Nothing before a yes.** The app asks once. Until the person said yes it
//!   looks at no launcher's folder, downloads nothing and takes no file.
//! - **Then only the known places** (`places`), and where there's none a
//!   download from Mojang (`download`) or a file the person picks, each only
//!   when they ask for it.
//! - **Every jar is checked** against the size and hash compiled into the app
//!   before anything is read from it, wherever it came from.
//! - **Without textures** every pack has plain colours, and the live view
//!   runs.
//!
//! How it runs:
//! - [`Textures`] is a state machine behind one watch channel: what's under
//!   way is a state, so nothing else starts beside it, and a command that
//!   comes too early or too late answers how things stand.
//! - A command runs to its end in its own call, which Tauri never drops: the
//!   page sees the progress by asking again ([`Textures::status`]).
//! - Reading, hashing and packing run off the async runtime, one at a time.
//! - Neither side names a file or an address to the other. The page asks for a
//!   dialog, Rust opens it, and the path stays here; failures are words
//!   ([`TexturesFailure`]), and nothing of this is ever logged.

mod dialog;
mod download;
mod files;
mod places;

use core::fmt;
use core::pin::Pin;
use core::time::Duration;
use std::path::PathBuf;
use std::sync::Arc;

use fleet_api_types::BoundedText;
use fleet_api_types::app::{
    CommandError, CommandErrorCode, TexturePackRequest, TexturesChange, TexturesFailure,
    TexturesState, TexturesStatus,
};
use fleet_textures::{Assets, JarIdentity, MINECRAFT, Pack};
use garde::Validate as _;
use tauri::async_runtime::spawn_blocking;
use tokio::sync::{Notify, Semaphore, watch};

pub use self::dialog::Dialog;
pub use self::download::CLIENT_JAR;
pub use self::files::TEXTURES_FOLDER;
pub use self::places::known_places;

use self::download::{Patience, Source};
use self::files::{Files, Stored};
use crate::error;

/// How long a piece of work waits for the one before it. The longest, a look
/// at every known place, takes a second or so.
const TURN_WAIT: Duration = Duration::from_mins(1);

/// The file a person picked, once they did; `None` if they closed the dialog.
pub type Picked<'a> = Pin<Box<dyn Future<Output = Option<PathBuf>> + Send + 'a>>;

/// Lets the person pick the jar: [`Dialog`], or a test's stand-in.
pub trait JarPicker: Send + Sync {
    /// Asks once.
    fn pick(&self) -> Picked<'_>;
}

/// How things stand.
enum Phase {
    /// What an earlier run left wasn't read yet.
    Unread,
    /// The app reads or writes its own two files: whoever asks waits for it,
    /// milliseconds.
    Filing,
    NotAsked,
    Declined,
    Looking,
    Downloading {
        done: usize,
        /// Ends the download. It keeps a word that came before the download
        /// listened.
        stop: Arc<Notify>,
    },
    Ready(Arc<Assets>),
    /// The person wants the textures, and there are none.
    Failed(TexturesFailure),
    /// A failure without a yes: a no that couldn't be stored or carried out,
    /// or an answer that couldn't be read. Only a new answer goes on from it.
    FailedWithoutAYes(TexturesFailure),
}

impl Phase {
    /// Whether nothing is under way.
    const fn is_settled(&self) -> bool {
        !matches!(
            self,
            Self::Unread | Self::Filing | Self::Looking | Self::Downloading { .. }
        )
    }

    /// Whether an earlier run's files were read, and ours aren't at work.
    const fn is_open(&self) -> bool {
        !matches!(self, Self::Unread | Self::Filing)
    }
}

/// The textures on this PC; see the module comment.
pub struct Textures {
    phase: watch::Sender<Phase>,
    /// The one jar the app reads.
    identity: JarIdentity,
    files: Files,
    places: Arc<[PathBuf]>,
    source: Source,
    picker: Box<dyn JarPicker>,
    /// One dialog at a time.
    dialog: Semaphore,
    /// One piece of work off the runtime at a time.
    turn: Arc<Semaphore>,
}

/// No path, no address and nothing of a jar.
impl fmt::Debug for Textures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Textures")
            .field("now", &self.now())
            .finish_non_exhaustive()
    }
}

impl Textures {
    /// The textures kept in `folder`, which needn't exist. A jar is looked for
    /// at `places`, downloaded from `address`, or picked with `picker`. It
    /// reads nothing yet.
    #[must_use]
    pub fn new(
        folder: PathBuf,
        places: Vec<PathBuf>,
        address: &str,
        picker: impl JarPicker + 'static,
    ) -> Self {
        let source = Source {
            address: address.to_owned(),
            patience: Patience::REAL,
            https_only: true,
        };
        Self::of(MINECRAFT, folder, places, source, picker)
    }

    /// As [`Self::new`], for a jar `identity` from `source`.
    fn of(
        identity: JarIdentity,
        folder: PathBuf,
        places: Vec<PathBuf>,
        source: Source,
        picker: impl JarPicker + 'static,
    ) -> Self {
        Self {
            phase: watch::Sender::new(Phase::Unread),
            identity,
            files: Files::new(folder),
            places: places.into(),
            source,
            picker: Box::new(picker),
            dialog: Semaphore::new(1),
            turn: Arc::new(Semaphore::new(1)),
        }
    }

    /// The `textures` command: how things stand, with a download's progress.
    /// The first call reads what an earlier run left, and where the person
    /// said yes and nothing usable is left, looks at the known places again.
    pub async fn status(&self) -> TexturesStatus {
        self.open().await;
        self.answer()
    }

    /// The `change_textures` command: does what the person asked for, and
    /// answers how things stand once it's done. One that doesn't fit the
    /// state changes nothing.
    pub async fn change(&self, change: TexturesChange) -> TexturesStatus {
        match change {
            TexturesChange::Accept => self.say(true).await,
            TexturesChange::Decline => self.say(false).await,
            TexturesChange::Download => self.download().await,
            TexturesChange::CancelDownload => self.cancel_download().await,
            TexturesChange::ChooseFile => self.choose_file().await,
        }
    }

    /// The person's answer to the app's question, at any time. A yes looks at
    /// the known places, again after a failure. A no ends a download, and
    /// takes away what's kept.
    async fn say(&self, wanted: bool) -> TexturesStatus {
        self.open().await;
        if wanted {
            let may = |now: &Phase| now.is_settled() && !matches!(now, Phase::Ready(_));
            if self.begin(may, Phase::Looking) {
                let (places, identity) = (Arc::clone(&self.places), self.identity);
                self.try_for_a_jar(move || places::look(&places, &identity))
                    .await;
            }
        } else {
            self.decline().await;
        }
        self.answer()
    }

    /// The jar from Mojang. Only after a yes that gave none; otherwise it does
    /// nothing.
    async fn download(&self) -> TexturesStatus {
        self.open().await;
        let stop = Arc::new(Notify::new());
        let mut before = None;
        self.phase.send_if_modified(|now| {
            if let Phase::Failed(why) = now {
                before = Some(*why);
                *now = Phase::Downloading {
                    done: 0,
                    stop: Arc::clone(&stop),
                };
            }
            before.is_some()
        });
        let Some(before) = before else {
            return self.answer();
        };
        // Both branches may be dropped: a dropped fetch closes its connection
        // and has written nothing, and the notice is for this download alone.
        let fetched = tokio::select! {
            fetched = self.fetch() => fetched,
            () = stop.notified() => Err(before),
        };
        match fetched {
            Ok(bytes) => {
                self.phase.send_replace(Phase::Looking);
                let identity = self.identity;
                self.try_for_a_jar(move || {
                    places::unpacked(&identity, &bytes[..]).map_err(|why| match why {
                        TexturesFailure::NotTheJar => TexturesFailure::WrongDownload,
                        other => other,
                    })
                })
                .await;
            }
            Err(why) => {
                self.phase.send_replace(Phase::Failed(why));
            }
        }
        self.answer()
    }

    /// The download's bytes, its progress told in the state.
    async fn fetch(&self) -> Result<Vec<u8>, TexturesFailure> {
        let size = usize::try_from(self.identity.size()).unwrap_or(usize::MAX);
        let progress = |bytes: usize| {
            // Nobody waits for a number, so nobody is woken.
            self.phase.send_if_modified(|now| {
                if let Phase::Downloading { done, .. } = now {
                    *done = bytes;
                }
                false
            });
        };
        self.source.fetch(size, progress).await
    }

    /// Ends a download, and answers once it ended. Everything is as it was
    /// before it.
    async fn cancel_download(&self) -> TexturesStatus {
        if self.stop_the_download() {
            self.until(Phase::is_settled).await;
        }
        self.status().await
    }

    /// Tells a running download to end; whether there's one.
    fn stop_the_download(&self) -> bool {
        match &*self.phase.borrow() {
            Phase::Downloading { stop, .. } => {
                stop.notify_one();
                true
            }
            _ => false,
        }
    }

    /// The jar from a file the person picks in a dialog of Windows'. Only after
    /// a yes that gave none, and one dialog at a time; otherwise it does
    /// nothing.
    async fn choose_file(&self) -> TexturesStatus {
        self.open().await;
        let failed = |now: &Phase| matches!(now, Phase::Failed(_));
        if !failed(&self.phase.borrow()) {
            return self.answer();
        }
        let Ok(_dialog) = self.dialog.try_acquire() else {
            return self.answer();
        };
        // No bound: a person may take their time, and nothing waits for them.
        let Some(path) = self.picker.pick().await else {
            return self.answer();
        };
        if self.begin(failed, Phase::Looking) {
            let identity = self.identity;
            self.try_for_a_jar(move || {
                places::read(&path, &identity).map_err(|why| match why {
                    // Gone since it was picked.
                    TexturesFailure::NotFound => TexturesFailure::Unreadable,
                    other => other,
                })
            })
            .await;
        }
        self.answer()
    }

    /// The `texture_pack` command: one record for each of the request's block
    /// states, in `fleet_textures`' layout, drawn from the jar's textures
    /// where there are any and in plain colours otherwise.
    ///
    /// # Errors
    /// [`CommandErrorCode::InvalidInput`] for a request over its bounds, and
    /// [`CommandErrorCode::Interrupted`] for a pack that couldn't be made.
    pub async fn pack(&self, request: TexturePackRequest) -> Result<Vec<u8>, CommandError> {
        request
            .validate()
            .map_err(|report| error::invalid(&report))?;
        self.open().await;
        let assets = match &*self.phase.borrow() {
            Phase::Ready(assets) => Some(Arc::clone(assets)),
            _ => None,
        };
        let pack = self
            .off_the_runtime(move || match assets {
                Some(assets) => assets.pack(&request.states),
                None => Pack::without_a_jar(&request.states),
            })
            .await;
        // The request's bound is below the crate's own, so a pack that failed
        // is work that waited too long or panicked.
        pack.and_then(Result::ok)
            .map(Pack::into_bytes)
            .ok_or_else(|| CommandError::new(CommandErrorCode::Interrupted))
    }

    /// Takes the no: what's under way ends first, then everything that's kept
    /// goes, and the answer stays.
    async fn decline(&self) {
        while !self.begin(Phase::is_settled, Phase::Filing) {
            self.stop_the_download();
            self.until(Phase::is_settled).await;
        }
        let files = self.files.clone();
        // Without a turn: no other work touches these files in this state, and
        // a no must not fail for a pack that takes its time. No timeout, as in
        // `off_the_runtime`.
        let done = spawn_blocking(move || {
            let said = files.say(false);
            let gone = files.forget();
            said.and(gone)
        });
        self.phase.send_replace(match done.await {
            Ok(Ok(())) => Phase::Declined,
            _ => Phase::FailedWithoutAYes(TexturesFailure::NotSaved),
        });
    }

    /// Reads what an earlier run left, once; whoever comes meanwhile waits.
    async fn open(&self) {
        if !self.begin(|now| matches!(now, Phase::Unread), Phase::Filing) {
            self.until(Phase::is_open).await;
            return;
        }
        let (files, identity) = (self.files.clone(), self.identity);
        let stored = self.off_the_runtime(move || files.open(&identity)).await;
        let found = match stored {
            Some(Stored::NotAsked) => Phase::NotAsked,
            Some(Stored::Declined) => Phase::Declined,
            Some(Stored::Ready(assets)) => Phase::Ready(Arc::new(assets)),
            Some(Stored::Wanted) => Phase::Looking,
            None => Phase::FailedWithoutAYes(TexturesFailure::Unreadable),
        };
        let look = matches!(found, Phase::Looking);
        self.phase.send_replace(found);
        if look {
            let (places, identity) = (Arc::clone(&self.places), self.identity);
            self.try_for_a_jar(move || places::look(&places, &identity))
                .await;
        }
    }

    /// Goes from a state `may` allows to `next`; whether it did. What was
    /// judged is what's left: nobody comes between.
    fn begin(&self, may: impl FnOnce(&Phase) -> bool, next: Phase) -> bool {
        self.phase.send_if_modified(|now| {
            let may = may(now);
            if may {
                *now = next;
            }
            may
        })
    }

    /// Waits until the state is one of `wanted`. Every state that isn't
    /// settled ends by itself: files are small, and a download has its
    /// [`Patience`].
    async fn until(&self, wanted: impl Fn(&Phase) -> bool) {
        // The sender is ours, so the channel can't close.
        let _ = self.phase.subscribe().wait_for(|now| wanted(now)).await;
    }

    /// Runs `get` and keeps the textures it gives, for the state
    /// [`Phase::Looking`] and until it's settled. The yes it rests on is
    /// stored first, so that what's kept always has it beside it.
    async fn try_for_a_jar(
        &self,
        get: impl FnOnce() -> Result<Assets, TexturesFailure> + Send + 'static,
    ) {
        let files = self.files.clone();
        let got = self.off_the_runtime(move || {
            files.say(true).map_err(|_| TexturesFailure::NotSaved)?;
            let assets = get()?;
            files.keep(&assets).map_err(|_| TexturesFailure::NotSaved)?;
            Ok(Arc::new(assets))
        });
        let got = got.await.unwrap_or(Err(TexturesFailure::Unreadable));
        self.phase
            .send_replace(got.map_or_else(Phase::Failed, Phase::Ready));
    }

    /// Runs `work` in `spawn_blocking`, once the work before it is done.
    /// `None` if that took too long, or `work` panicked.
    async fn off_the_runtime<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Option<T> {
        let turn = Arc::clone(&self.turn).acquire_owned();
        let turn = tokio::time::timeout(TURN_WAIT, turn).await.ok()?.ok()?;
        // No timeout: files of bounded size on the person's own disk, and a
        // thread that hangs on one can't be stopped. The turn goes with it, so
        // nothing piles up behind it.
        let work = spawn_blocking(move || {
            let _turn = turn;
            work()
        });
        work.await.ok()
    }

    /// What the page is told.
    fn answer(&self) -> TexturesStatus {
        TexturesStatus {
            minecraft: BoundedText::new(self.identity.version()),
            download_bytes: u32::try_from(self.identity.size()).unwrap_or(u32::MAX),
            now: self.now(),
        }
    }

    /// The state in the page's words.
    fn now(&self) -> TexturesState {
        match &*self.phase.borrow() {
            Phase::NotAsked => TexturesState::NotAsked,
            Phase::Declined => TexturesState::Declined,
            // The app's own files, for milliseconds: nobody is told of them
            // but by a call that came between two states.
            Phase::Unread | Phase::Filing | Phase::Looking => TexturesState::Looking,
            Phase::Downloading { done, .. } => TexturesState::Downloading {
                done_bytes: u32::try_from(*done).unwrap_or(u32::MAX),
            },
            Phase::Ready(_) => TexturesState::Ready,
            Phase::Failed(why) | Phase::FailedWithoutAYes(why) => {
                TexturesState::Failed { why: *why }
            }
        }
    }
}

#[cfg(test)]
mod tests;
