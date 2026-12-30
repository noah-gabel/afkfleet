//! [`HangFile`]: where a managed agent keeps what's noted of its bots' hangs,
//! so that its next run goes on from it (Plan.md P18.49).
//!
//! The file is `<cert_file>.hangs.json`, beside the agent's certificate: the
//! one folder the agent writes to anyway, at each renewal, and the one that
//! outlives its container. It holds no secret: bot IDs, and when each bot's
//! last sessions hung, by the host's wall clock in UTC.
//!
//! - **Written** at every change, one write at a time, whole, and in one step
//!   (a temp file, synced, renamed over it), so an agent that dies at any
//!   moment leaves the notes from before the change or from after it. The
//!   actors wait for it ([`HangNotes`](fleet_runtime::HangNotes)).
//! - **Read** once, before the run has a bot. A missing file is an agent that
//!   has nothing to note; one that can't be read costs the bots their counts
//!   and nothing else.
//! - **A write that fails** is one `warn`, and the next change writes
//!   everything again.

use core::time::Duration;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use chrono::DateTime;
use fleet_core::bot::{HangNote, Hangs};
use fleet_core::id::BotId;
use fleet_runtime::HangKeeper;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

use crate::enroll::files::{ReplaceError, replace, temp_path};

/// What's added to the certificate's path.
const SUFFIX: &str = ".hangs.json";

/// The version of the file's content.
const VERSION: u32 = 1;

/// The most the agent reads of the file: a hundred bytes a bot, for ten times
/// as many as any agent runs.
const MOST_BYTES: u64 = 1024 * 1024;

/// How long the agent's start waits for the file.
const LOAD_TIMEOUT: Duration = Duration::from_secs(5);

/// The file a managed agent keeps its bots' hangs in; see the
/// [module docs](self).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HangFile {
    path: PathBuf,
}

impl HangFile {
    /// The file beside the certificate at `cert_file`.
    #[must_use]
    pub fn beside(cert_file: &Path) -> Self {
        let mut path = cert_file.as_os_str().to_owned();
        path.push(SUFFIX);
        Self { path: path.into() }
    }

    /// The file's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The notes of the agent's last run: none where there's no file, and,
    /// with a `warn`, where it can't be read.
    pub async fn load(&self) -> BTreeMap<BotId, HangNote> {
        let path = self.path.clone();
        let reading = tokio::task::spawn_blocking(move || read(&path));
        let read = match tokio::time::timeout(LOAD_TIMEOUT, reading).await {
            Ok(Ok(read)) => read,
            Ok(Err(_)) => Err(LoadError::Io(io::ErrorKind::Other.into())),
            Err(_) => Err(LoadError::Io(io::ErrorKind::TimedOut.into())),
        };
        match read {
            Ok(notes) => {
                if !notes.is_empty() {
                    info!(
                        bots = notes.len(),
                        "bots of this agent hung within its last run; their counts go on"
                    );
                }
                notes
            }
            Err(error) => {
                warn!(
                    path = %self.path.display(),
                    %error,
                    "what was noted of the bots' hangs can't be read; every bot starts without any"
                );
                BTreeMap::new()
            }
        }
    }

    /// Writes down what `keeper` is to keep, as it changes, until `stop`,
    /// and what's left then.
    pub async fn keep(self, mut keeper: HangKeeper, stop: CancellationToken) {
        loop {
            let unkept = tokio::select! {
                // First of all what isn't written yet. Both are cancel-safe.
                biased;
                unkept = keeper.changed() => unkept,
                () = stop.cancelled() => return,
            };
            let path = self.path.clone();
            let stored = Stored::of(unkept.notes());
            // No timeout: a write that was given up would go on, and meet the
            // next one in the temp file. The actors bound their own wait, and
            // the run its wait for this task.
            let written = tokio::task::spawn_blocking(move || write(&path, &stored)).await;
            let error = match written {
                Ok(Ok(())) => None,
                Ok(Err(error)) => Some(error),
                Err(_) => Some(StoreError::Unfinished),
            };
            if let Some(error) = error {
                warn!(
                    %error,
                    "what's noted of the bots' hangs can't be written; if the agent starts again now, it counts fewer"
                );
            }
            // Also when it failed: the bots go on, and the next change writes
            // everything again.
            keeper.done(&unkept);
        }
    }
}

/// The file's content, in the one version there is.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    version: u32,
    bots: BTreeMap<BotId, StoredNote>,
}

/// What the file holds of one bot.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StoredNote {
    /// [`HangNote::GoesOn`]: when each hang was, in milliseconds since 1970
    /// in UTC.
    HungAtMs(Vec<i64>),
    /// [`HangNote::Stopped`].
    Stopped,
}

impl Stored {
    fn of(notes: &BTreeMap<BotId, HangNote>) -> Self {
        let bots = notes.iter().filter_map(|(&bot, note)| {
            let note = match note {
                HangNote::Nothing => return None,
                HangNote::GoesOn(hangs) => {
                    StoredNote::HungAtMs(hangs.times().map(|at| at.timestamp_millis()).collect())
                }
                HangNote::Stopped => StoredNote::Stopped,
            };
            Some((bot, note))
        });
        Self {
            version: VERSION,
            bots: bots.collect(),
        }
    }

    fn notes(self) -> Result<BTreeMap<BotId, HangNote>, LoadError> {
        if self.version != VERSION {
            return Err(LoadError::Version(self.version));
        }
        self.bots
            .into_iter()
            .map(|(bot, note)| {
                let note = match note {
                    StoredNote::HungAtMs(times) => {
                        let times = times
                            .into_iter()
                            .map(|time| {
                                DateTime::from_timestamp_millis(time).ok_or(LoadError::Time)
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        HangNote::GoesOn(Hangs::at(times))
                    }
                    StoredNote::Stopped => HangNote::Stopped,
                };
                Ok((bot, note))
            })
            .collect()
    }
}

/// Reads the file at `path`, if there is one, to its bound.
fn read(path: &Path) -> Result<BTreeMap<BotId, HangNote>, LoadError> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MOST_BYTES + 1).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MOST_BYTES {
        return Err(LoadError::TooLarge);
    }
    serde_json::from_slice::<Stored>(&bytes)?.notes()
}

/// Replaces the file at `path` with `stored`.
fn write(path: &Path, stored: &Stored) -> Result<(), StoreError> {
    let bytes = serde_json::to_vec(stored)?;
    replace(path, &temp_path(path), &bytes)?;
    Ok(())
}

/// Why the file couldn't be read.
#[derive(Debug, thiserror::Error)]
enum LoadError {
    /// The OS's error, or the read took too long.
    #[error("it can't be read: {0}")]
    Io(#[from] io::Error),
    /// It's larger than [`MOST_BYTES`].
    #[error("it's larger than any this agent writes")]
    TooLarge,
    /// It isn't what the agent writes.
    #[error("it isn't what this agent writes: {0}")]
    Format(#[from] serde_json::Error),
    /// Another version of the agent wrote it.
    #[error("it has version {0}, which this agent doesn't know")]
    Version(u32),
    /// A hang's time is out of range.
    #[error("one of its times is out of range")]
    Time,
}

/// Why the file couldn't be written.
#[derive(Debug, thiserror::Error)]
enum StoreError {
    /// A file operation failed.
    #[error(transparent)]
    Replace(#[from] ReplaceError),
    /// The notes couldn't be put into JSON.
    #[error("the notes can't be put into JSON: {0}")]
    Format(#[from] serde_json::Error),
    /// The write's thread ended before it did.
    #[error("the write ended early")]
    Unfinished,
}
