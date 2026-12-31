//! The run: the translator's folder made ready, `ViaProxy` started in it, and its output read to the end.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};
use std::{fs, thread};

use crate::lines::{self, Held, Level, Line};
use crate::say::{Part, Said};
use crate::tally::Tally;

/// What the image holds for `ViaProxy`'s folder, read-only.
pub(crate) const HOME: &str = "/opt/translator";
/// `ViaProxy`'s own folder, in memory: it writes its settings there at every start.
pub(crate) const FOLDER: &str = "/tmp/translator";

/// How often what was held back is summed up.
const REPORT_EVERY: Duration = Duration::from_hours(1);
/// How often it's looked whether Java still runs. Its outputs close with it, unless a program it started
/// holds one open.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// How much of one line is read. The rest of a longer one is let go, unread.
const LINE: usize = 16 * 1024;
/// What a line is that says again that it listens. `ViaProxy` says it once.
const LISTENS_AGAIN: Held = Held {
    level: Level::Warn,
    kind: "said again that it listens",
    fault: None,
};
/// How many lines wait to be counted before Java waits in turn.
const WAITING: usize = 1024;

/// Makes `folder` ready for a start, as if there had never been one: `ViaProxy` finds our plugin and
/// `ViaBedrock`'s settings in it, and nothing an earlier run left.
///
/// # Errors
///
/// The folder can't be made, or the image lacks a file.
pub(crate) fn prepare(home: &Path, folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::create_dir(folder)?;
    fs::write(
        folder.join("viabedrock.yml"),
        fs::read(home.join("viabedrock.yml"))?,
    )?;
    let plugins = folder.join("plugins");
    fs::create_dir(&plugins)?;
    for plugin in fs::read_dir(home.join("plugins"))? {
        let plugin = plugin?;
        fs::write(plugins.join(plugin.file_name()), fs::read(plugin.path())?)?;
    }
    Ok(())
}

/// Starts `command` and reads its output until it ends. Answers its exit code, or 1 where it was ended
/// here: without our plugin, or when its start failed.
///
/// # Errors
///
/// It couldn't be started or waited for, or our own output is gone.
pub(crate) fn run(command: &mut Command, out: &mut impl Write) -> io::Result<u8> {
    Said::text(Level::Info, "the translator starts").to(out)?;
    let mut child = command
        // ViaProxy reads commands there. It gets none, whoever is attached to the container.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let read = follow(&mut child, out);
    if !matches!(read, Ok(Outcome::Ended)) {
        child.kill()?;
    }
    let status = child.wait()?;
    match read? {
        Outcome::Ended => ended(status, out),
        Outcome::Stopped(why) => {
            Said::text(Level::Error, why).to(out)?;
            Ok(1)
        }
    }
}

/// How the reading came to its end.
enum Outcome {
    /// Java closed its outputs, or it ended.
    Ended,
    /// It goes on, and mustn't.
    Stopped(&'static str),
}

/// Reads both outputs until they close or Java ends, and says what there is to say.
fn follow(child: &mut Child, out: &mut impl Write) -> io::Result<Outcome> {
    let (sender, receiver) = sync_channel(WAITING);
    if let Some(output) = child.stdout.take() {
        read_apart(output, sender.clone());
    }
    if let Some(output) = child.stderr.take() {
        read_apart(output, sender);
    }
    let ended = || child.try_wait().map(|status| status.is_some());
    listen(&receiver, REPORT_EVERY, ended, out)
}

/// Reads one output on a thread of its own, which ends with it or with whoever listens.
fn read_apart(output: impl Read + Send + 'static, sender: SyncSender<Line>) {
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        let mut line = Vec::new();
        while let Ok(true) = read_line(&mut output, &mut line) {
            if sender
                .send(lines::read(&String::from_utf8_lossy(&line)))
                .is_err()
            {
                break;
            }
        }
    });
}

/// Counts what comes until nobody sends any more, with a report `every` so often and one at the end. Once
/// `ended` says that Java did, what's still on its way has until the next look to come.
///
/// Code that took the translator over writes these lines as it likes. So each sentence a line can set off
/// is said once in a start, and so many of them at most ([`Tally`]): it can't push the older lines out of
/// Docker's log. Only the report comes again, by the clock.
fn listen(
    receiver: &Receiver<Line>,
    every: Duration,
    mut ended: impl FnMut() -> io::Result<bool>,
    out: &mut impl Write,
) -> io::Result<Outcome> {
    let mut tally = Tally::default();
    let mut plugin_on = false;
    let mut listens = false;
    let mut report = Instant::now() + every;
    let mut look = Instant::now() + LOOK_EVERY;
    let mut last_look = false;
    let outcome = loop {
        // By the clock before the next line, so that lines without a pause can't put them off.
        let now = Instant::now();
        if now >= report {
            for said in tally.report() {
                said.to(out)?;
            }
            report = now + every;
        }
        if now >= look {
            if last_look {
                break Outcome::Ended;
            }
            last_look = ended()?;
            look = now + LOOK_EVERY;
        }
        match receiver.recv_timeout(report.min(look).saturating_duration_since(now)) {
            Ok(Line::PluginOn) => plugin_on = true,
            // ViaProxy goes on without a plugin it couldn't load, and a bot would then play without ours.
            Ok(Line::Listens) if !plugin_on => {
                break Outcome::Stopped("ended: ViaProxy came up without the plugin");
            }
            Ok(Line::Listens) if listens => tell(&mut tally, LISTENS_AGAIN, out)?,
            Ok(Line::Listens) => {
                listens = true;
                Said::text(Level::Info, "the translator listens").to(out)?;
            }
            Ok(Line::StartFailed) => {
                break Outcome::Stopped("ended: ViaProxy's start failed");
            }
            Ok(Line::Held(held)) => tell(&mut tally, held, out)?,
            Ok(Line::Nothing) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break Outcome::Ended,
        }
    };
    for said in tally.report() {
        said.to(out)?;
    }
    Ok(outcome)
}

fn tell(tally: &mut Tally, held: Held, out: &mut impl Write) -> io::Result<()> {
    tally.add(held).map_or(Ok(()), |said| said.to(out))
}

/// Reads one line without its end into `line`, at most [`LINE`] bytes of it. Answers whether there was one.
fn read_line(output: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<bool> {
    line.clear();
    let mut any = false;
    loop {
        let (used, ends) = {
            let bytes = match output.fill_buf() {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            if bytes.is_empty() {
                return Ok(any);
            }
            let end = bytes.iter().position(|byte| *byte == b'\n');
            let of_this_line = end.unwrap_or(bytes.len());
            let room = LINE.saturating_sub(line.len());
            line.extend(bytes.iter().take(of_this_line.min(room)));
            (of_this_line + usize::from(end.is_some()), end.is_some())
        };
        any = true;
        output.consume(used);
        if ends {
            return Ok(true);
        }
    }
}

/// Says how the translator ended, and answers the code to end with.
fn ended(status: ExitStatus, out: &mut impl Write) -> io::Result<u8> {
    let code = status.code().map(i64::from);
    let (what, number) = code.map_or(
        ("the translator was ended by signal ", signal(status)),
        |code| ("the translator ended with code ", code.unsigned_abs()),
    );
    let level = if code == Some(0) {
        Level::Info
    } else {
        Level::Error
    };
    Said::new(level, vec![Part::Text(what), Part::Count(number)]).to(out)?;
    Ok(code.map_or(1, |code| u8::try_from(code).unwrap_or(1)))
}

#[cfg(unix)]
fn signal(status: ExitStatus) -> u64 {
    use std::os::unix::process::ExitStatusExt;

    status
        .signal()
        .and_then(|signal| u64::try_from(signal).ok())
        .unwrap_or_default()
}

/// The image is Linux's; elsewhere a program always ends with a code.
#[cfg(not(unix))]
const fn signal(_: ExitStatus) -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// A folder of this test's own, removed with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("afkfleet-translator-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn heard(lines: &[Line], every: Duration) -> (Outcome, Vec<String>) {
        let (sender, receiver) = sync_channel(lines.len());
        for line in lines {
            sender.send(*line).unwrap();
        }
        drop(sender);
        let mut out = Vec::new();
        let outcome = listen(&receiver, every, || Ok(false), &mut out).unwrap();
        let said = String::from_utf8(out).unwrap();
        (outcome, said.lines().map(ToOwned::to_owned).collect())
    }

    const HOUR: Duration = Duration::from_hours(1);

    #[test]
    fn a_start_finds_the_plugin_and_the_settings_and_nothing_of_an_earlier_run() {
        let folder = Folder::new("prepare");
        let (home, run) = (folder.0.join("home"), folder.0.join("run"));
        fs::create_dir_all(home.join("plugins")).unwrap();
        fs::write(home.join("plugins/ours.jar"), "ours").unwrap();
        fs::write(home.join("viabedrock.yml"), "settings").unwrap();
        prepare(&home, &run).unwrap();
        fs::write(run.join("saves.json"), "an account").unwrap();
        fs::write(run.join("viabedrock.yml"), "rewritten").unwrap();

        prepare(&home, &run).unwrap();

        let mut names: Vec<_> = fs::read_dir(&run)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["plugins", "viabedrock.yml"]);
        assert_eq!(fs::read(run.join("plugins/ours.jar")).unwrap(), b"ours");
        assert_eq!(fs::read(run.join("viabedrock.yml")).unwrap(), b"settings");
    }

    #[test]
    fn a_missing_plugins_folder_stops_the_start() {
        let folder = Folder::new("missing");
        let home = folder.0.join("home");
        fs::create_dir(&home).unwrap();
        fs::write(home.join("viabedrock.yml"), "settings").unwrap();

        prepare(&home, &folder.0.join("run")).unwrap_err();
    }

    #[test]
    fn it_listens_once_the_plugin_is_on() {
        let (outcome, said) = heard(&[Line::PluginOn, Line::Listens], HOUR);

        assert!(matches!(outcome, Outcome::Ended));
        assert_eq!(said, ["INFO the translator listens"]);
    }

    #[test]
    fn it_says_once_that_it_listens_and_counts_what_says_so_again() {
        let mut lines = vec![Line::PluginOn];
        lines.extend([Line::Listens; 1000]);

        let (_, said) = heard(&lines, HOUR);

        assert_eq!(
            said,
            [
                "INFO the translator listens",
                "WARN held back, the first of its kind: said again that it listens",
                "INFO held back since the last report: warnings=999 notes=0",
                "WARN 999 times: said again that it listens",
            ]
        );
    }

    /// Code that took the translator over writes what it likes into Java's output. What it can make the
    /// keeper say is all here: every kind with every fault, at both levels, and that it listens.
    #[test]
    fn whatever_comes_it_says_only_so_much_in_one_start() {
        let mut lines = vec![Line::PluginOn];
        for (logger, _, words) in crate::kinds::tests::lines("") {
            for fault in lines::FAULTS {
                for level in ["ERROR", "WARN"] {
                    let line = lines::read(&format!("{level}|{logger}|{fault}|{words}"));
                    lines.extend([line, line, Line::Listens]);
                }
            }
        }

        let (_, said) = heard(&lines, HOUR);

        let mut once = said.clone();
        once.sort();
        once.dedup();
        assert_eq!(
            (said.len(), once.len()),
            (84, 84),
            "of {} lines",
            lines.len()
        );
    }

    #[test]
    fn it_never_listens_without_the_plugin() {
        let (outcome, said) = heard(&[Line::Nothing, Line::Listens, Line::PluginOn], HOUR);

        assert!(matches!(
            outcome,
            Outcome::Stopped("ended: ViaProxy came up without the plugin")
        ));
        assert_eq!(said, Vec::<String>::new());
    }

    #[test]
    fn a_start_that_failed_ends_it() {
        let (outcome, _) = heard(&[Line::PluginOn, Line::StartFailed], HOUR);

        assert!(matches!(
            outcome,
            Outcome::Stopped("ended: ViaProxy's start failed")
        ));
    }

    #[test]
    fn what_was_held_back_is_reported_at_the_end_too() {
        let held = Line::Held(Held {
            level: Level::Warn,
            kind: "unknown sound",
            fault: None,
        });

        let (_, said) = heard(&[held, held], HOUR);

        assert_eq!(
            said,
            [
                "WARN held back, the first of its kind: unknown sound",
                "INFO held back since the last report: warnings=2 notes=0",
                "WARN 2 times: unknown sound",
            ]
        );
    }

    #[test]
    fn a_report_comes_while_it_runs() {
        let (sender, receiver) = sync_channel(1);
        let held = Line::Held(Held {
            level: Level::Info,
            kind: "note",
            fault: None,
        });
        sender.send(held).unwrap();
        let (mut ours, mut theirs) = std::io::pipe().unwrap();
        let listens = thread::spawn(move || {
            listen(
                &receiver,
                Duration::from_millis(1),
                || Ok(false),
                &mut theirs,
            )
        });
        let mut said = [0_u8; 56];

        // It says so while the sender is still there: the read ends with the report's bytes.
        ours.read_exact(&mut said).unwrap();

        assert_eq!(
            String::from_utf8_lossy(&said),
            "INFO held back since the last report: warnings=0 notes=1"
        );
        drop(sender);
        assert!(matches!(listens.join().unwrap().unwrap(), Outcome::Ended));
    }

    #[test]
    fn a_report_comes_though_the_next_line_always_waits_already() {
        let note = Line::Held(Held {
            level: Level::Info,
            kind: "note",
            fault: None,
        });

        let (_, said) = heard(&[note, note, note], Duration::ZERO);

        assert_eq!(
            said,
            ["INFO held back since the last report: warnings=0 notes=1"; 3]
        );
    }

    #[test]
    fn an_output_somebody_holds_open_doesnt_outlive_the_translator() {
        let (sender, receiver) = sync_channel(1);
        sender.send(Line::PluginOn).unwrap();
        let (_released, release) = sync_channel::<()>(0);
        let holds = thread::spawn(move || {
            let _ = release.recv_timeout(Duration::from_secs(10));
            drop(sender);
        });

        let outcome = listen(&receiver, HOUR, || Ok(true), &mut Vec::new()).unwrap();

        assert!(matches!(outcome, Outcome::Ended));
        assert!(!holds.is_finished(), "it waited for the output to close");
    }

    #[test]
    fn a_line_is_read_up_to_its_bound_and_the_next_one_whole() {
        let mut text = vec![b'x'; LINE * 3];
        text.extend(b"\nnext\n\nlast");
        // A small buffer, so that a line comes in many pieces.
        let mut output = BufReader::with_capacity(7, text.as_slice());
        let mut line = Vec::new();
        let mut read = Vec::new();

        while read_line(&mut output, &mut line).unwrap() {
            read.push(line.clone());
        }

        assert_eq!(read.len(), 4);
        assert_eq!(read[0], vec![b'x'; LINE]);
        assert_eq!(read[1..], [b"next".to_vec(), Vec::new(), b"last".to_vec()]);
    }

    #[test]
    fn a_program_that_isnt_there_is_an_error() {
        run(
            &mut Command::new("afkfleet-no-such-program"),
            &mut Vec::new(),
        )
        .unwrap_err();
    }

    /// Runs `script` as the translator; only where there's a shell, which the image's build has.
    #[cfg(unix)]
    fn script(script: &str) -> (u8, String) {
        let mut out = Vec::new();
        let code = run(Command::new("sh").args(["-c", script]), &mut out).unwrap();
        (code, String::from_utf8(out).unwrap())
    }

    #[cfg(unix)]
    #[test]
    fn both_outputs_are_read_and_the_code_is_handed_on() {
        let (code, said) = script(
            "echo \"INFO|ViaProxy||Enabled plugin 's7-bedrock'\"; \
             echo 'INFO|ViaProxy||Binding proxy server to 0.0.0.0:25568'; \
             echo 'Marked_Player7 192.0.2.77' >&2; exit 7",
        );

        assert_eq!(code, 7);
        assert!(!said.contains("Marked"), "{said}");
        assert!(!said.contains("192"), "{said}");
        for line in [
            "INFO the translator starts",
            "INFO the translator listens",
            "WARN 1 times: line of the Java runtime's own",
            "ERROR the translator ended with code 7",
        ] {
            assert!(said.lines().any(|said| said == line), "{line} in\n{said}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_program_the_translator_started_doesnt_keep_the_container_up() {
        let started = Instant::now();

        let (code, said) = script("sleep 20 & echo 'Marked_Player7'; exit 7");

        assert_eq!(code, 7);
        assert!(started.elapsed() < Duration::from_secs(10), "{said}");
        // What was written before the end is counted all the same.
        for line in [
            "WARN 1 times: line of the Java runtime's own",
            "ERROR the translator ended with code 7",
        ] {
            assert!(said.lines().any(|said| said == line), "{line} in\n{said}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_translator_without_the_plugin_is_ended() {
        let (code, said) =
            script("echo 'INFO|ViaProxy||Binding proxy server to 0.0.0.0:25568'; exec sleep 600");

        assert_eq!(code, 1);
        assert_eq!(
            said,
            "INFO the translator starts\nERROR ended: ViaProxy came up without the plugin\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_translator_that_was_killed_says_by_which_signal() {
        let (code, said) = script("kill -9 $$");

        assert_eq!(code, 1);
        assert!(
            said.ends_with("ERROR the translator was ended by signal 9\n"),
            "{said}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn nobody_can_tell_the_translator_anything() {
        let (code, _) = script("read -r line; exit $?");

        assert_eq!(code, 1, "it finds the end at once");
    }
}
