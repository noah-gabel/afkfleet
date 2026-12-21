//! azalea's item table, loaded once for the process before the first bot
//! connects (P17.15).
//!
//! azalea 0.17.0 keeps every item's default components (what makes an
//! item food, a tool or a glider) in one table, which it parses from
//! 1.29 MB of JSON at its first use, behind a `LazyLock`. That first use
//! would be the first item a bot holds, on that bot's own host thread,
//! while every other bot that reads the table then waits behind it. So
//! the connector starts loading it
//! ([`table`]) on a thread of its own, `fleet-mc-items`: off the host
//! threads, off the runtime's threads, once for the process. A session's
//! driver waits for it before anything else, within its connect deadline,
//! so no bot uses the table before it's there.
//!
//! **A load that fails** (azalea's parse panics, or the thread can't be
//! started) leaves azalea's table unusable: a `LazyLock` whose setup
//! panicked panics at every later use. It's logged once at `error`, and
//! every session then ends at its start as crashed, the way a session that
//! can't start ends; nothing waits on it.

use std::panic::{self, AssertUnwindSafe};
use std::sync::{LazyLock, OnceLock};
use std::thread;

use azalea::registry::item::default_components::ALL_DEFAULT_COMPONENTS;
use tokio::sync::watch;
use tracing::{debug, error};

/// The name of the thread that loads the table.
const THREAD: &str = "fleet-mc-items";

/// Where the load is. A failed load is a closed channel: its sender is
/// gone without having said `Loaded`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Load {
    /// The thread is still at it.
    Loading,
    /// azalea's table is there.
    Loaded,
}

/// A load of azalea's item table, as the sessions that wait for it see it.
#[derive(Debug, Clone)]
pub(super) struct ItemTable {
    load: watch::Receiver<Load>,
}

/// azalea's item table couldn't be loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("azalea's item table couldn't be loaded")]
pub(super) struct LoadFailed;

impl ItemTable {
    /// Starts `load` on a thread of its own, named `fleet-mc-items`. The
    /// thread ends with the load; nothing joins it.
    pub(super) fn start(load: impl FnOnce() + Send + 'static) -> Self {
        let (loaded, receiver) = watch::channel(Load::Loading);
        let spawned = thread::Builder::new()
            .name(THREAD.to_owned())
            .spawn(move || {
                // Nothing of the load's is used after a panic: azalea's
                // table stays poisoned, and the sender is dropped.
                if panic::catch_unwind(AssertUnwindSafe(load)).is_err() {
                    error!(
                        "azalea's item table couldn't be loaded; no bot can start until the process is restarted"
                    );
                } else if loaded.send(Load::Loaded).is_err() {
                    debug!("no session waits for azalea's item table");
                }
            });
        // A thread that never started dropped its closure, and with it the
        // sender: the sessions hear that the load failed.
        if let Err(error) = spawned {
            error!(%error, "azalea's item table couldn't be loaded; its thread didn't start");
        }
        Self { load: receiver }
    }

    /// Waits until the table is loaded.
    ///
    /// # Errors
    /// [`LoadFailed`] if the load panicked or its thread never started.
    pub(super) async fn ready(&self) -> Result<(), LoadFailed> {
        let mut load = self.load.clone();
        // tokio's `wait_for` reads the value before it looks at the
        // sender, so a load that finished, and whose thread then dropped
        // the sender, is loaded. The read lock it hands back is dropped
        // here. It's cancel safe.
        load.wait_for(|load| *load == Load::Loaded)
            .await
            .map(|_| ())
            .map_err(|_| LoadFailed)
    }
}

/// The process's one load of azalea's item table, started at the first
/// call: in a process that connects bots, when its first connector is made.
pub(super) fn table() -> &'static ItemTable {
    static TABLE: OnceLock<ItemTable> = OnceLock::new();
    TABLE.get_or_init(|| {
        ItemTable::start(|| {
            let table = LazyLock::force(&ALL_DEFAULT_COMPONENTS);
            debug!(items = table.data.len(), "azalea's item table is loaded");
        })
    })
}

#[cfg(test)]
impl ItemTable {
    /// A table that is there.
    pub(super) fn loaded() -> Self {
        let (_loaded, load) = watch::channel(Load::Loaded);
        Self { load }
    }

    /// A table whose load failed.
    pub(super) fn failed() -> Self {
        let (_failed, load) = watch::channel(Load::Loading);
        Self { load }
    }

    /// A table still loading, until the returned sender says otherwise or
    /// is dropped.
    pub(super) fn loading() -> (Self, watch::Sender<Load>) {
        let (sender, load) = watch::channel(Load::Loading);
        (Self { load }, sender)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::time::Duration;
    use std::sync::mpsc::sync_channel;
    use std::time::Instant;

    use fleet_testkit::log_capture;
    use tracing::Level;

    /// How long a test waits for a load to end: real time, since the load
    /// runs on a thread of its own. azalea's own table took 147 ms in a
    /// debug build (P17.20); a test's own load does next to nothing. A wait
    /// that runs out fails the test instead of holding it until nextest's
    /// limit.
    const PATIENCE: Duration = Duration::from_secs(30);

    /// [`ItemTable::ready`], within [`PATIENCE`] of real time. A wait that
    /// runs out fails the test with `waited_for`.
    async fn ready_in_time(table: &ItemTable, waited_for: &str) -> Result<(), LoadFailed> {
        tokio::time::timeout(PATIENCE, table.ready())
            .await
            .unwrap_or_else(|_| panic!("{waited_for}: not ready within {PATIENCE:?}"))
    }

    #[tokio::test]
    async fn the_table_loads_on_a_thread_of_its_own() {
        let (name, named) = sync_channel(1);

        let table = ItemTable::start(move || {
            let _ = name.send(std::thread::current().name().map(str::to_owned));
        });
        let loaded = ready_in_time(&table, "the load on its own thread").await;

        assert_eq!(loaded, Ok(()));
        assert_eq!(named.recv().ok().flatten().as_deref(), Some(THREAD));
    }

    /// A session that asks while the thread is at it waits for it. The
    /// first wait is on paused time, which moves on at once while the
    /// thread is held; the second, once the thread may go on, on real time
    /// again, which moves on only as the thread does.
    #[tokio::test(start_paused = true)]
    async fn a_session_that_asks_while_it_loads_waits_for_the_load() {
        let (go, gate) = sync_channel::<()>(0);
        let table = ItemTable::start(move || {
            let _ = gate.recv();
        });

        let early = tokio::time::timeout(Duration::from_secs(1), table.ready()).await;
        go.send(()).unwrap();
        tokio::time::resume();
        let later = ready_in_time(&table, "the load the session waited for").await;

        assert!(early.is_err(), "ready before the load: {early:?}");
        assert_eq!(later, Ok(()));
    }

    /// azalea's parse panics on a table it can't read. Every session that
    /// waits hears that the load failed, now and later, and a human reads
    /// one `error`.
    #[tokio::test]
    async fn a_load_that_panics_is_a_failed_table_and_one_error() {
        log_capture::install().unwrap();

        let table = ItemTable::start(|| panic!("the item table can't be read"));
        let first = ready_in_time(&table, "the load that panics").await;
        let again = ready_in_time(&table.clone(), "the load that panicked, asked again").await;

        assert_eq!(first, Err(LoadFailed));
        assert_eq!(again, Err(LoadFailed));
        assert_eq!(
            log_capture::count_at(
                "fleet_mc::connector::items",
                Level::ERROR,
                "azalea's item table couldn't be loaded; no bot can start until the process is restarted"
            ),
            1
        );
    }

    #[test]
    fn the_test_tables_say_what_they_are() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let (loading, sender) = ItemTable::loading();
        drop(sender);

        let results = runtime.block_on(async {
            [
                ItemTable::loaded().ready().await,
                ItemTable::failed().ready().await,
                loading.ready().await,
            ]
        });

        assert_eq!(results, [Ok(()), Err(LoadFailed), Err(LoadFailed)]);
    }

    /// The process loads azalea's table once, whoever asks, and it's
    /// azalea's own.
    #[tokio::test]
    async fn the_process_loads_azaleas_table_once() {
        let first = table();
        let second = table();

        assert!(core::ptr::eq(first, second));
        assert_eq!(
            ready_in_time(first, "the process's load of azalea's table").await,
            Ok(())
        );
        assert!(!ALL_DEFAULT_COMPONENTS.data.is_empty());
    }

    /// Measures the load of azalea's item table on its own thread, in the
    /// test's process, where nothing has used it yet: `just load` runs it
    /// in a release build and prints the line.
    #[tokio::test]
    async fn load_azaleas_item_table_on_its_own_thread() {
        let begun = Instant::now();

        let loaded = ready_in_time(table(), "the process's load of azalea's table").await;
        let took = begun.elapsed();

        assert_eq!(loaded, Ok(()));
        println!(
            "LOAD item table: {took:.1?} to load azalea's item table ({} items) on its own thread",
            ALL_DEFAULT_COMPONENTS.data.len()
        );
    }
}
