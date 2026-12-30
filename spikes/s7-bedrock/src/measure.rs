//! What a long stay does to the translator, written down from beside it: `measure <every how many
//! minutes>`, in a container of its own that shares the translator's processes and reads its log
//! (compose.stay.yaml). It changes nothing in the translator but for one thing: it has Java collect its
//! garbage before it reads how much of the heap is in use.
//!
//! `translator.txt` has a sample a line and each kind of warning by its name (../s7-login's), and
//! `answers.txt` how long the server took for each of the plugin's questions.

#[path = "../../s7-login/src/kinds.rs"]
mod kinds;

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::inside::{folder, note};

/// The translator's log, followed from its first line on, into the next file when it begins one.
struct Log {
    path: PathBuf,
    file: Option<BufReader<fs::File>>,
    half: String,
}

impl Log {
    fn lines(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        self.rest(&mut lines);
        // Another file under the name: the old one is read to its end by now.
        if self.size() < self.read() {
            self.file = None;
            self.rest(&mut lines);
        }
        lines
    }

    fn size(&self) -> u64 {
        fs::metadata(&self.path).map_or(0, |about| about.len())
    }

    fn read(&mut self) -> u64 {
        use std::io::Seek as _;
        self.file.as_mut().and_then(|file| file.stream_position().ok()).unwrap_or(0)
    }

    fn rest(&mut self, lines: &mut Vec<String>) {
        if self.file.is_none() {
            self.file = fs::File::open(&self.path).ok().map(BufReader::new);
        }
        let Some(file) = &mut self.file else { return };
        let mut raw = Vec::new();
        while file.read_until(b'\n', &mut raw).is_ok_and(|count| count > 0) {
            self.half.push_str(&String::from_utf8_lossy(&raw));
            raw.clear();
            if self.half.ends_with('\n') {
                lines.push(std::mem::take(&mut self.half));
            }
        }
    }
}

/// `[12:00:01] [thread/LEVEL] (Logger) words`: the level, the logger and the words.
fn head(line: &str) -> Option<(&str, &str, &str)> {
    let (_, rest) = line.trim_end().strip_prefix('[')?.split_once("] [")?;
    let (thread, rest) = rest.split_once("] (")?;
    let (logger, words) = rest.split_once(") ")?;
    Some((thread.rsplit_once('/')?.1, logger, words))
}

/// The number behind `name` in one of the plugin's lines.
fn number(words: &str, name: &str) -> Option<u64> {
    words.split_once(name)?.1.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// What the log said, by kind, and the question that is open.
#[derive(Default)]
struct Said {
    warned: BTreeMap<String, u64>,
    lately: BTreeMap<String, u64>,
    asked: Option<u64>,
    sounds: u64,
}

impl Said {
    fn take(&mut self, line: &str) {
        let Some((level, logger, words)) = head(line) else { return };
        if let Some(ours) = words.strip_prefix("[STDOUT]: S7: ") {
            if ours.starts_with("asks for distance") {
                self.asked = self.asked.or(number(ours, "nanos="));
            } else if ours.starts_with("the server answers for") {
                if let (Some(asked), Some(now)) = (self.asked.take(), number(ours, "nanos=")) {
                    let line = format!("{:.1} ms", now.saturating_sub(asked) as f64 / 1e6);
                    append("answers.txt", &line);
                }
            } else if let Some(count) = number(ours, "sounds left out: ") {
                self.sounds = count;
            }
            return;
        }
        if !matches!(level, "WARN" | "ERROR" | "FATAL") {
            return;
        }
        let kind = kinds::kind(logger, words).map_or_else(
            || {
                append("unknown.txt", line.trim_end());
                format!("{level} of another kind")
            },
            str::to_owned,
        );
        *self.warned.entry(kind.clone()).or_insert(0) += 1;
        *self.lately.entry(kind).or_insert(0) += 1;
    }
}

/// Without a word on the screen: there are many of these.
fn append(file: &str, line: &str) {
    use std::io::Write as _;
    let line = format!("{} {line}", chrono::Utc::now().format("%H:%M:%S"));
    let _ = fs::OpenOptions::new().create(true).append(true).open(folder().join(file)).and_then(|mut to| writeln!(to, "{line}"));
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// A field of a file of `name value` lines.
fn field(text: &str, name: &str) -> u64 {
    text.lines().find_map(|line| line.strip_prefix(name)?.split_whitespace().next()?.parse().ok()).unwrap_or(0)
}

fn java() -> Option<String> {
    fs::read_dir("/proc").ok()?.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned())
        .find(|pid| pid.bytes().all(|c| c.is_ascii_digit()) && read(format!("/proc/{pid}/comm")).trim() == "java")
}

fn jcmd(pid: &str, what: &str) -> String {
    Command::new("jcmd").args([pid, what]).output().map_or_else(|error| error.to_string(), |out| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// How much of Java's heap is in use, and how much it has taken from the system, in KiB.
fn heap(pid: &str) -> (u64, u64) {
    let text = jcmd(pid, "GC.heap_info");
    let parts: Vec<&str> = text.lines().filter(|line| line.contains("used ") && !line.trim_start().starts_with("Metaspace") && !line.trim_start().starts_with("class space")).collect();
    let sum = |name: &str| parts.iter().filter_map(|line| number(line, name)).sum::<u64>();
    (sum("used "), if text.contains("committed ") && text.contains("garbage-first") { sum("committed ") } else { sum("total ") })
}

fn sample(minute: u64, pid: &str, said: &mut Said) {
    let group = format!("/proc/{pid}/root/sys/fs/cgroup");
    let (all, stat) = (read(format!("{group}/memory.current")).trim().parse::<u64>().unwrap_or(0) / 1024, read(format!("{group}/memory.stat")));
    let kib = |name: &str| field(&stat, name) / 1024;
    let status = read(format!("/proc/{pid}/status"));
    let before = heap(pid);
    let collected = jcmd(pid, "GC.run").contains("Command executed successfully");
    let after = heap(pid);
    let logs: u64 = fs::read_dir("/logs").into_iter().flatten().flatten().filter_map(|entry| entry.metadata().ok()).map(|about| about.len()).sum();
    note("translator.txt", &format!(
        "minute {minute} KiB: container={all} processes={} kernel={} files={} resident={} heap={} after a collection={} ({collected}) of {}; threads={} logs={} cpu={} s sounds left out={}",
        kib("anon "), kib("kernel "), kib("file "), field(&status, "VmRSS:"), before.0, after.0, after.1, field(&status, "Threads:"), logs / 1024,
        field(&read(format!("{group}/cpu.stat")), "usage_usec ") / 1_000_000, said.sounds
    ));
    for (kind, count) in &std::mem::take(&mut said.lately) {
        note("translator.txt", &format!("    {count} of {} {kind}", said.warned[kind]));
    }
}

/// Until the stay's end, or the translator's: then this container's processes end with it.
pub fn measure(every: u64) {
    let mut log = Log { path: "/logs/latest.log".into(), file: None, half: String::new() };
    let mut said = Said::default();
    let here = |file: &str| folder().join(file).exists();
    while !here("stay.txt") && !here("end") {
        std::thread::sleep(Duration::from_millis(500));
    }
    let Some(pid) = java() else { return note("translator.txt", "no translator to be seen") };
    note("java.txt", &format!("{}\n{}\n{}", jcmd(&pid, "VM.command_line"), jcmd(&pid, "VM.flags"), jcmd(&pid, "VM.version")));
    // A minute into the stay, and then a minute before each menu: the collection isn't in their way.
    let (started, mut due) = (Instant::now(), 1);
    loop {
        let over = here("end");
        for line in log.lines() {
            said.take(&line);
        }
        if over || started.elapsed() >= Duration::from_secs(due * 60) {
            sample(started.elapsed().as_secs() / 60, &pid, &mut said);
            due = if due == 1 && every > 2 { every - 1 } else { due + every };
        }
        if over {
            return note("translator.txt", "the end");
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
