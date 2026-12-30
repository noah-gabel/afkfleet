//! What a managed agent keeps of its bots' hangs over its own restarts
//! (Plan.md P18.49): the file, and when the conductor forgets a bot.

use core::time::Duration;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use chrono::{DateTime, Utc};
use fleet_agent::managed::conductor::Instruction;
use fleet_agent::managed::hangs::HangFile;
use fleet_core::bot::HangNote;
use fleet_core::id::BotId;
use fleet_runtime::HangNotes;
use rstest::rstest;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::conductor::capture;
use crate::pki::test_dir;
use crate::rig::{Rig, anchor, assign, bot, spec, spec_on};

type Notes = BTreeMap<BotId, HangNote>;

const UNREAD: &str =
    "what was noted of the bots' hangs can't be read; every bot starts without any";
const UNWRITTEN: &str = "what's noted of the bots' hangs can't be written; an agent that starts again now goes on from what was written last";

/// Hangs at the given milliseconds since the epoch.
fn hangs(times: &[i64]) -> HangNote {
    HangNote::at(times.iter().map(|&time| at(time)))
}

fn at(time: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(time).unwrap()
}

/// Within the last minutes before the rig starts ([`anchor`]).
const FIRST: i64 = 1_789_999_900_123;
const SECOND: i64 = 1_789_999_960_456;
const THIRD: i64 = 1_789_999_961_000;

/// The file beside the certificate in `dir`.
fn file_in(dir: &Path) -> HangFile {
    HangFile::beside(&dir.join("agent.crt"))
}

/// Notes that change once each time a spare bot is forgotten, and whoever
/// writes them to `file`: the tests' way to have notes written, which only a
/// bot's actor makes.
struct Kept {
    notes: HangNotes,
    spares: u8,
    stop: CancellationToken,
    task: JoinHandle<()>,
}

impl Kept {
    fn start(file: &HangFile, notes: Notes) -> Self {
        let spares = (100..110).map(|spare| (bot(spare), hangs(&[FIRST])));
        let notes = HangNotes::new(&notes.into_iter().chain(spares).collect(), anchor());
        let stop = CancellationToken::new();
        let task = tokio::spawn(file.clone().keep(notes.keeper(), stop.clone()));
        Self {
            notes,
            spares: 100,
            stop,
            task,
        }
    }

    /// The last change: only what the test wants written is left.
    fn settle_for(&self, bots: &Notes) {
        self.notes.retain(|bot| bots.contains_key(&bot));
    }

    /// One change.
    fn change(&mut self) {
        self.notes.forget(bot(self.spares));
        self.spares += 1;
    }

    /// Ends the writer as the run does, and waits for it.
    async fn stop(self) {
        self.stop.cancel();
        self.ended().await;
    }

    async fn ended(self) {
        tokio::time::timeout(Duration::from_secs(5), self.task)
            .await
            .expect("the writer ends")
            .unwrap();
    }
}

/// Writes `notes` to `file` and nothing else.
async fn write(file: &HangFile, notes: &Notes) {
    let kept = Kept::start(file, notes.clone());
    kept.settle_for(notes);
    // Stopped at once: it still writes what it hasn't written yet.
    kept.stop().await;
}

fn some_notes() -> Notes {
    Notes::from([
        (bot(1), hangs(&[FIRST])),
        (bot(2), hangs(&[FIRST, SECOND])),
        (bot(3), hangs(&[FIRST, SECOND, THIRD])),
    ])
}

fn text_of(file: &HangFile) -> String {
    fs::read_to_string(file.path()).unwrap()
}

#[test]
fn the_file_is_beside_the_certificate_and_named_after_it() {
    let file = HangFile::beside(Path::new("/data/agent.crt"));

    assert_eq!(file.path(), Path::new("/data/agent.crt.hangs.json"));
}

#[tokio::test]
async fn an_agents_next_run_reads_what_its_last_one_noted() {
    let (logs, _guard) = capture();
    let dir = test_dir("hangs", "round_trip");
    let file = file_in(&dir);

    write(&file, &some_notes()).await;

    assert_eq!(file.load().await, some_notes());
    let names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["agent.crt.hangs.json"], "no temp is left");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(file.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert_eq!(logs.lines_with(UNWRITTEN).unwrap().len(), 0);
}

/// What a later version of the agent must still read.
#[tokio::test]
async fn the_file_holds_a_version_and_each_bots_times() {
    let file = file_in(&test_dir("hangs", "format"));

    write(&file, &some_notes()).await;

    let [one, two, three] = [bot(1), bot(2), bot(3)];
    assert_eq!(
        text_of(&file),
        format!(
            r#"{{"version":1,"hung_at_ms":{{"{one}":[{FIRST}],"{two}":[{SECOND},{FIRST}],"{three}":[{THIRD},{SECOND},{FIRST}]}}}}"#
        )
    );
}

/// An agent's first run, or one whose bots never hung.
#[tokio::test]
async fn a_missing_file_notes_nothing_and_isnt_worth_a_word() {
    let (logs, _guard) = capture();
    let file = file_in(&test_dir("hangs", "missing"));

    assert_eq!(file.load().await, Notes::new());

    assert_eq!(logs.text(), "");
}

#[rstest]
#[case::empty("empty", String::new())]
#[case::cut_off("cut_off", r#"{"version":1,"hung_at_ms":{"#.to_owned())]
#[case::no_object("no_object", "[1]".to_owned())]
#[case::another_version("version", r#"{"version":2,"hung_at_ms":{}}"#.to_owned())]
#[case::more_than_it_knows("field", r#"{"version":1,"hung_at_ms":{},"more":1}"#.to_owned())]
#[case::no_bot("bot", r#"{"version":1,"hung_at_ms":{"AfkBot1":[1]}}"#.to_owned())]
#[case::no_note("note", format!(r#"{{"version":1,"hung_at_ms":{{"{}":"stopped"}}}}"#, bot(1)))]
#[case::no_time("time", format!(r#"{{"version":1,"hung_at_ms":{{"{}":[{}]}}}}"#, bot(1), i64::MAX))]
#[case::too_large("size", format!(r#"{{"version":1,"hung_at_ms":{{}}}}{}"#, " ".repeat(1024 * 1024)))]
#[tokio::test]
async fn a_file_that_cant_be_read_is_one_warning_and_no_notes(
    #[case] name: &str,
    #[case] text: String,
) {
    let (logs, _guard) = capture();
    let file = file_in(&test_dir("hangs", &format!("unread_{name}")));
    fs::write(file.path(), &text).unwrap();

    assert_eq!(file.load().await, Notes::new());

    let lines = logs.lines_with(UNREAD).unwrap();
    assert_eq!(lines.len(), 1, "{}", logs.text());
    assert_eq!(lines[0]["level"], "WARN");
    assert_eq!(text_of(&file), text, "it's left as it is");
}

#[tokio::test]
async fn a_folder_in_the_files_place_is_one_warning_and_no_notes() {
    let (logs, _guard) = capture();
    let file = file_in(&test_dir("hangs", "folder"));
    fs::create_dir(file.path()).unwrap();

    assert_eq!(file.load().await, Notes::new());

    assert_eq!(logs.lines_with(UNREAD).unwrap().len(), 1);
}

/// The next change replaces a file that couldn't be read, and a temp that an
/// earlier run left half written.
#[tokio::test]
async fn whatever_was_there_is_replaced_whole() {
    let dir = test_dir("hangs", "replaced");
    let file = file_in(&dir);
    fs::write(file.path(), "x".repeat(4096)).unwrap();
    fs::write(dir.join("agent.crt.hangs.json.tmp"), "half a fi").unwrap();

    write(&file, &some_notes()).await;

    assert_eq!(file.load().await, some_notes());
    assert!(!dir.join("agent.crt.hangs.json.tmp").exists());
}

#[tokio::test]
async fn of_more_times_than_stop_a_bot_the_newest_count() {
    let file = file_in(&test_dir("hangs", "more_times"));
    let (one, fourth) = (bot(1), THIRD + 1);
    let text =
        format!(r#"{{"version":1,"hung_at_ms":{{"{one}":[{FIRST},{fourth},{SECOND},{THIRD}]}}}}"#);
    fs::write(file.path(), text).unwrap();

    let notes = file.load().await;

    assert_eq!(notes, Notes::from([(one, hangs(&[SECOND, THIRD, fourth]))]));
}

/// What a run puts right of its last one's notes reaches the file, though no
/// bot changes anything: the run after it reads it so.
#[tokio::test]
async fn what_a_runs_start_puts_right_is_written() {
    let file = file_in(&test_dir("hangs", "put_right"));
    write(&file, &some_notes()).await;
    let now = at(SECOND);

    let notes = HangNotes::new(&file.load().await, now);
    let stop = CancellationToken::new();
    stop.cancel();
    file.clone().keep(notes.keeper(), stop).await;

    let read = file.load().await;
    assert_eq!(read.get(&bot(2)), Some(&hangs(&[FIRST, SECOND])));
    assert_eq!(read.get(&bot(3)), Some(&hangs(&[FIRST, SECOND, SECOND])));
}

/// The bots go on without it, and the next change tries again.
#[tokio::test]
async fn a_file_that_cant_be_written_is_a_warning_a_change_until_it_can() {
    let (logs, _guard) = capture();
    let dir = test_dir("hangs", "unwritten");
    let file = file_in(&dir.join("gone"));
    let mut kept = Kept::start(&file, some_notes());
    for failed in 1..=2 {
        kept.change();
        tokio::time::timeout(Duration::from_secs(5), async {
            while logs.lines_with(UNWRITTEN).unwrap().len() < failed {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("each change is tried");
    }

    fs::create_dir(dir.join("gone")).unwrap();
    kept.settle_for(&some_notes());
    kept.stop().await;

    let lines = logs.lines_with(UNWRITTEN).unwrap();
    assert_eq!(lines.len(), 2, "{}", logs.text());
    assert_eq!(lines[0]["level"], "WARN");
    assert_eq!(file.load().await, some_notes());
}

/// A bot the server doesn't list any more isn't this agent's; whoever runs it
/// next counts anew, and so does this agent, if it gets the bot again.
#[tokio::test(start_paused = true)]
async fn a_full_reconcile_forgets_the_hangs_of_every_bot_it_leaves_out() {
    let mut rig = Rig::noted(&some_notes());
    rig.hello().await;

    rig.instruct(Instruction::Reconcile(vec![assign(spec(2), None)]))
        .await;

    assert_eq!(rig.hangs.of(bot(1)), HangNote::NOTHING);
    assert_eq!(rig.hangs.of(bot(2)), hangs(&[FIRST, SECOND]));
    assert_eq!(rig.hangs.of(bot(3)), HangNote::NOTHING);
    rig.stop().await;
}

/// The bot never ran here: it still waited for another one's removal.
#[tokio::test(start_paused = true)]
async fn an_unassign_of_a_bot_that_waits_forgets_its_hangs() {
    let mut rig = Rig::noted(&some_notes());
    rig.hello().await;
    rig.instruct(Instruction::Reconcile(vec![
        assign(spec(1), None),
        // On the account that bot 1 plays.
        assign(spec_on(2, 1), None),
    ]))
    .await;
    assert_eq!(rig.running().await, [bot(1)]);
    assert_eq!(rig.hangs.of(bot(2)), hangs(&[FIRST, SECOND]));

    rig.instruct(Instruction::Unassign(bot(2))).await;

    assert_eq!(rig.hangs.of(bot(2)), HangNote::NOTHING);
    assert_eq!(rig.hangs.of(bot(1)), hangs(&[FIRST]));
    rig.stop().await;
}
