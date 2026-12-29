//! Spike S7, work package 1 (Plan.md P18.43; README.md): one visit to one server with a real Bedrock
//! login, to see whether the server answers the plugin's question. **The user runs it, alone, with a
//! spare account.** The AI only ever runs it against the rig (rig/run.sh), without Microsoft.
//!
//! The login is ViaProxy's own and happens inside its container. This program never holds a token: it
//! reads the container's output through a list of what may pass (`filter`), and deletes the one folder
//! the login was saved in when it ends.

mod account;
mod args;
mod filter;
mod kinds;
mod log;
mod menu;
mod stay;
mod summary;
mod translator;
mod visit;
mod words;

use std::{
    io::Write as _,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use account::Account;
use args::{Visit, Wish};
use log::Log;
use visit::{Open, Shared};

#[tokio::main]
async fn main() -> ExitCode {
    // A panic's own words could hold anything: only its place is shown.
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location().map_or_else(String::new, |place| {
            format!(
                " ({}:{})",
                Path::new(place.file())
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy(),
                place.line()
            )
        });
        eprintln!("s7-login: an internal error{place}");
    }));
    let rig = std::env::var_os(translator::RIG).is_some();
    let Some(out) = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(|root| folder(root, rig))
    else {
        return ExitCode::FAILURE;
    };
    let account = Account::new(&out);
    let code = match args::read(std::env::args().skip(1), rig) {
        Err(why) => {
            eprintln!("{why}\n\n{}", args::USAGE);
            2
        }
        Ok(Wish::Forget) => u8::from(!forget(&account)),
        Ok(Wish::Visit(visit)) => u8::from(!run(visit, &out, &account).await),
    };
    // Not `return`: a thread that still waits for a key would hold the program back.
    std::process::exit(code.into());
}

/// Where the login is saved and the summary written. The rig has a folder of its own, so that no test
/// ever reads, copies or deletes a real login.
fn folder(root: &Path, rig: bool) -> PathBuf {
    root.join("target")
        .join(if rig { "s7-login-rig" } else { "s7-login" })
}

/// Deletes the login, and says so only once it's gone.
fn forget(account: &Account) -> bool {
    match account.delete() {
        Ok(()) => {
            println!("The login is deleted from this PC.");
            true
        }
        Err(_) => {
            println!(
                "\n!!! THE LOGIN COULDN'T BE DELETED. Delete this folder by hand now:\n!!! {}\n",
                account.folder().display()
            );
            false
        }
    }
}

/// Whatever ends the program from outside: Ctrl-C, Ctrl-Break, the window closed, Windows going down.
async fn stopped() {
    #[cfg(windows)]
    {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_logoff, ctrl_shutdown};
        let (Ok(mut c), Ok(mut pause), Ok(mut close), Ok(mut logoff), Ok(mut down)) = (
            ctrl_c(),
            ctrl_break(),
            ctrl_close(),
            ctrl_logoff(),
            ctrl_shutdown(),
        ) else {
            return std::future::pending().await;
        };
        tokio::select! { _ = c.recv() => {} _ = pause.recv() => {} _ = close.recv() => {} _ = logoff.recv() => {} _ = down.recv() => {} }
    }
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut int), Ok(mut term), Ok(mut hup)) = (
            signal(SignalKind::interrupt()),
            signal(SignalKind::terminate()),
            signal(SignalKind::hangup()),
        ) else {
            return std::future::pending().await;
        };
        tokio::select! { _ = int.recv() => {} _ = term.recv() => {} _ = hup.recv() => {} }
    }
}

/// Says what will happen, and waits for a yes.
async fn agreed(visit: &Visit) -> bool {
    println!(
        "This joins {}:{} ONCE with a Bedrock account, stays {} s and leaves.\n\
         - Use a SPARE account you can afford to lose, on a server that allows you to do this.\n\
         - The login is Microsoft's own page, in your browser. This tool never sees the password.\n\
         - {}\n\
         - {}",
        visit.host,
        visit.port,
        visit.stay.as_secs(),
        visit.device(),
        if visit.keep {
            "The login STAYS on this PC afterwards (--keep), until --forget."
        } else {
            "The login is deleted from this PC at the end, whatever happens."
        }
    );
    if let Some(trial) = &visit.trial {
        println!(
            "- The menu trial runs `{}` and moves {} stacks into the menu and back. Hold exactly {} stacks\n  of ONE cheap item, and nothing you'd miss.",
            trial.command, trial.stacks, trial.stacks
        );
    }
    if std::env::var_os(translator::RIG).is_some() {
        println!(
            "- THE RIG: {} is set, so this is a test on this PC alone.",
            translator::RIG
        );
    }
    print!("Type yes to go on: ");
    let _ = std::io::stdout().flush();
    let answer = tokio::task::spawn_blocking(|| {
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).map(|_| answer)
    });
    matches!(answer.await, Ok(Ok(answer)) if answer.trim().eq_ignore_ascii_case("yes"))
}

async fn run(wanted: Visit, out: &Path, account: &Account) -> bool {
    let stopped = stopped();
    tokio::pin!(stopped);
    let agreed = tokio::select! { yes = agreed(&wanted) => yes, () = &mut stopped => false };
    if !agreed {
        println!("\nNothing was done.");
        return false;
    }
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let Ok(log) = Log::new(out, &stamp) else {
        println!("target/s7-login can't be written to.");
        return false;
    };
    let shared = Shared::new(log, &wanted);
    let raw = shared.log.path.clone();
    translator::remove().await;
    let Ok(kept) = account.prepare() else {
        return forget(account);
    };

    let open = Open::default();
    let folder: Arc<Path> = Arc::from(account.folder());
    let (keep, whole) = (wanted.keep, {
        let (shared, open, folder, out) = (
            Arc::clone(&shared),
            Arc::clone(&open),
            Arc::clone(&folder),
            PathBuf::from(out),
        );
        async move {
            shared
                .log
                .say("The translator's image is built (a few minutes the first time)…");
            translator::build(&wanted, &folder, &out).await?;
            visit::visit(wanted, Arc::clone(&shared), open, folder, kept).await
        }
    });
    // In a task of its own: a fault in it ends the visit, and never what comes after it.
    let mut visit = tokio::spawn(whole);
    let (cut_short, hurry) = tokio::select! {
        ended = &mut visit => (ended.unwrap_or_else(|_| Err("the tool itself broke".into())).err(), false),
        () = &mut stopped => (Some("you stopped it".into()), true),
    };
    visit.abort();
    shared.leaves();
    println!("Cleaning up…");
    if hurry {
        // Windows gives a closed window's program about five seconds. The bot still leaves first: a server
        // keeps one that only falls silent, and turns the next visit away for it.
        leave(&open, std::time::Duration::from_secs(1)).await;
        translator::remove().await;
    }
    let gone = end(&open, account, keep, &shared).await;
    translator::tidy(&folder).await;

    if let Some(why) = &cut_short {
        println!("\nIt ended early: {why}.");
    }
    let early = cut_short.is_some();
    let text = shared.found(|found| {
        found.cut_short = cut_short;
        found.write()
    });
    let path = out.join(format!("summary-{stamp}.md"));
    match std::fs::write(&path, &text) {
        Ok(()) => println!(
            "\n{text}\nThe summary: {}\nThe raw log: {}\nRead both before you pass them on, delete them when you're done, and commit neither.",
            path.display(),
            raw.display()
        ),
        Err(_) => println!(
            "\n{text}\nThe summary couldn't be written to {}.",
            path.display()
        ),
    }
    gone && !early
}

async fn leave(open: &Open, patience: std::time::Duration) {
    use fleet_core::mc::SessionHandle as _;
    let session = open.lock().await.session.take();
    if let Some(session) = session {
        let _ = tokio::time::timeout(patience, session.disconnect()).await;
        // Its goodbye has to get through the translator.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
}

/// Ends the bot and the translator, and then the login, in this order: ViaProxy writes the login anew
/// as long as it runs.
async fn end(open: &Open, account: &Account, keep: bool, shared: &Shared) -> bool {
    leave(open, std::time::Duration::from_secs(3)).await;
    let translator = open.lock().await.translator.take();
    if let Some(translator) = translator {
        translator.stop().await;
    }
    if keep {
        if let Ok(true) = account.keep() {
            println!(
                "The login is KEPT in {}\nDelete it with --forget, or delete that folder.",
                account.folder().display()
            );
            shared.log.note("the login is kept");
            return true;
        }
        println!("There is no login to keep.");
    }
    let gone = forget(account);
    shared.log.note(if gone {
        "the login is deleted"
    } else {
        "THE LOGIN COULDN'T BE DELETED"
    });
    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rig_never_gets_the_real_logins_folder() {
        let root = Path::new("repository");
        let (own, rig) = (folder(root, false), folder(root, true));
        assert_eq!(own, root.join("target").join("s7-login"));
        assert!(
            !rig.starts_with(&own) && !own.starts_with(&rig),
            "{}",
            rig.display()
        );
        assert!(
            rig.starts_with(root.join("target")),
            "git ignores that one alone"
        );
    }
}
