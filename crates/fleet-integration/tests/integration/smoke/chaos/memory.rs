//! The translator out of memory (Plan.md P18.51; ADR-0067, part A): its limit
//! holds, so it dies alone. The agent, the Java bots, the server and the rest
//! of the host never notice.
//!
//! The chaos world's stack with the translator on, as `compose.bedrock.yaml`
//! has it, and a neighbour of nobody's on the same Docker. Then the
//! translator's container is filled from the inside:
//! - **By programs of its own image,** started in its own container (`docker
//!   exec`), so the kernel counts every byte against the translator's own
//!   limit, never against a container beside it. Each is the web server of the
//!   image's Java, listening on the container's loopback alone, that writes to
//!   its whole heap at its start and then keeps it.
//! - **With small ones first,** as many as it takes ([`next_heap`]): one after
//!   the other, each measured once its whole heap is written, until what's left
//!   below the limit is at most half of what the translator's own Java holds.
//! - **Then in a leap over the limit** ([`LEAP`]): one that wants several times
//!   what is left. The kernel has nothing to give it and ends the largest
//!   program. That's the translator's own Java, since the leap can't grow
//!   beyond what was left. With two small ones, whatever the translator held,
//!   it could: on GitHub's ARM runners that was 400 MiB, and 392 were left. The
//!   leap was gone at the next look, and the translator ran on.
//! - **Not Java's own bound** on its heap, `-Xmx`: that would hold with no limit
//!   on the container at all.
//!
//! **What this doesn't say:** that a translator which creeps up to its limit
//! ends there. Filled in small steps, until nobody asked for much more, it once
//! stood still at its limit for the 4 minutes the test looked on, unhealthy:
//! the kernel found file pages to throw out, the programs read them back, and
//! Docker starts no container again for its health. The limit held all the
//! while, and nobody beside it noticed.
//!
//! Without the limit, or with one above what the test fills, nothing ends and
//! the test says how much the container holds. Where one of the test's own
//! programs ended and the translator didn't, it says that. What it saw is
//! printed where it passed too (`.config/nextest.toml`): a run tells by how
//! much the translator was the largest.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use fleet_api_types::bots::BotStatusKind;
use serde_json::Value;

use super::super::RemovedOnDrop;
use super::super::stack::{QUICK, SLOW};
use super::held;
use super::world::{BOTS, Chaos, busybox_image, until};

const PROJECT: &str = "afkfleet-chaos-memory";
/// The container that has nothing to do with afkfleet, by name.
const NEIGHBOUR: &str = "afkfleet-chaos-memory-neighbour";
/// The translator's memory limit, in MiB: `compose.bedrock.yaml`'s own.
const LIMIT: u64 = 1024;
/// The heap of each small program, in MB. It holds 30 to 60 MB beside it.
const SMALL: u16 = 50;
/// The heap of the last one, in MB: with what's there by then, far over the
/// limit, whatever the translator holds.
const LEAP: u16 = 800;
/// The port the first of them listens on. Each has the next one, which tells it
/// from the others.
const FIRST_PORT: u16 = 9001;
/// The translator's own Java, and the test's programs, in the image.
const JAVA: &str = "/opt/java/openjdk/bin/java";
const WEB_SERVER: &str = "/opt/java/openjdk/bin/jwebserver";
/// What each of the test's programs runs, beside its heap and its port.
const PROGRAM: [&str; 8] = [
    WEB_SERVER,
    "-J-XX:+AlwaysPreTouch",
    "-J-XX:+UseSerialGC",
    "-J-XX:-UsePerfData",
    "-b",
    "127.0.0.1",
    "-d",
    "/tmp",
];
/// Whether the translator runs, its health, and how often Docker started it
/// again.
const STATE: &str = "{{.State.Status}}, {{.State.Health.Status}}, {{.RestartCount}} restarts";

/// What Docker says of each of `containers` that nothing happened to: the
/// same every time.
fn untouched(chaos: &mut Chaos, containers: &[String]) -> Vec<String> {
    let mut args = vec!["inspect"];
    args.extend(containers.iter().map(String::as_str));
    let inspect = chaos.stack.docker(&args);
    assert!(inspect.success, "{}", inspect.stderr);
    let inspected: Vec<Value> = serde_json::from_str(&inspect.stdout).unwrap();
    inspected
        .iter()
        .map(|container| {
            [
                "/Name",
                "/Id",
                "/State/StartedAt",
                "/RestartCount",
                "/State/Status",
                "/State/OOMKilled",
                "/State/Health/Status",
            ]
            .map(|at| format!("{at} {}", container.pointer(at).unwrap_or(&Value::Null)))
            .join(", ")
        })
        .collect()
}

/// The IDs of the containers, any on this Docker, that ran out of memory
/// since `since` (Unix time): the kernel's own word for each. Docker's list
/// comes back empty once in a while, so whoever needs it asks again.
fn out_of_memory(chaos: &mut Chaos, since: i64) -> Vec<String> {
    let until = chrono::Utc::now().timestamp().to_string();
    let since = since.to_string();
    let events = chaos.stack.docker(&[
        "events",
        "--since",
        &since,
        "--until",
        &until,
        "--filter",
        "event=oom",
        "--format",
        "{{.Actor.ID}}",
    ]);
    assert!(events.success, "{}", events.stderr);
    let mut ids: Vec<String> = events.stdout.lines().map(str::to_owned).collect();
    ids.dedup();
    ids
}

/// Every Java bot online, as its agent reports it now, and joined once.
async fn assert_online(chaos: &mut Chaos, when: &str) {
    for (bot, name) in chaos.bots.clone().into_iter().zip(BOTS) {
        let shown = chaos.shown(bot).await.expect("the server answers");
        assert_eq!(
            shown.status.kind.known(),
            Some(BotStatusKind::Reported),
            "{when}: {name}"
        );
        assert!(Chaos::reported_online(&shown), "{when}: {name}: {shown:?}");
        assert_eq!(chaos.joins(name), 1, "{when}: {name} left its server");
    }
}

/// The heap of the next program, in MB, where the translator's own Java holds
/// `java` MiB and `room` are left below the limit. The leap comes only once the
/// room is at most half of `java`: it ends as large as that room, so it can't
/// become the largest program, which is the one the kernel ends.
const fn next_heap(room: u64, java: u64) -> u16 {
    if room > java / 2 { SMALL } else { LEAP }
}

/// What a container holds, in MiB, out of Docker's `501.2MiB / 1GiB`.
fn mebibytes(usage: &str) -> Option<u64> {
    let held = usage.split('/').next()?.trim();
    let digits = held.trim_end_matches(|letter: char| letter.is_ascii_alphabetic());
    let (whole, tenths) = digits.split_once('.').unwrap_or((digits, "0"));
    let whole: u64 = whole.parse().ok()?;
    Some(match held.strip_prefix(digits)? {
        "B" | "KiB" => 0,
        "MiB" => whole,
        // `1.5GiB`, and `1.021GiB`: three places at most.
        "GiB" => {
            whole * 1024 + format!("{tenths:0<3}").get(..3)?.parse::<u64>().ok()? * 1024 / 1000
        }
        _ => return None,
    })
}

/// One look into the translator's container.
#[derive(Debug)]
struct Look {
    /// What it holds, in MiB. Docker leaves out file pages nobody used lately,
    /// which the kernel would throw out first.
    held: u64,
    /// The translator's own Java: its process ID, and the MiB it holds.
    java: Option<(u32, u64)>,
    /// The test's programs: the port of each, and the MiB it holds.
    programs: BTreeMap<u16, u64>,
    /// What [`STATE`] says.
    state: String,
}

impl Look {
    /// Whether the container still runs as it did when the test began.
    fn runs(&self) -> bool {
        self.state.starts_with("running,") && self.state.ends_with(" 0 restarts")
    }
}

/// The translator's own Java and the test's programs, out of what `docker top`
/// lists as `pid,rss,args`.
fn running(top: &str) -> (Option<(u32, u64)>, BTreeMap<u16, u64>) {
    let mut java = None;
    let mut programs = BTreeMap::new();
    for line in top.lines() {
        let mut words = line.split_whitespace();
        let (Some(pid), Some(kibibytes)) = (
            words.next().and_then(|pid| pid.parse().ok()),
            words.next().and_then(|rss| rss.parse::<u64>().ok()),
        ) else {
            continue;
        };
        let holds = kibibytes / 1024;
        match words.next() {
            Some(JAVA) => java = Some((pid, holds)),
            Some(WEB_SERVER) => {
                if let Some(port) = words.last().and_then(|port| port.parse().ok()) {
                    programs.insert(port, holds);
                }
            }
            _ => {}
        }
    }
    (java, programs)
}

/// Looks into the container. Docker reads for a second or two what it holds.
fn look_into(chaos: &mut Chaos, translator: &str) -> Look {
    let usage = chaos.stack.docker(&[
        "stats",
        "--no-stream",
        "--format",
        "{{.MemUsage}}",
        translator,
    ]);
    let top = chaos
        .stack
        .docker(&["top", translator, "-o", "pid,rss,args"]);
    let state = chaos
        .stack
        .docker(&["inspect", "--format", STATE, translator]);
    let (java, programs) = running(&top.stdout);
    Look {
        held: mebibytes(&usage.stdout).unwrap_or_default(),
        java,
        programs,
        state: state.stdout.trim().to_owned(),
    }
}

/// Starts a program with a heap of `heap` MB in the translator's container, which
/// listens on `port`. What Docker says against it, where it refuses: a container
/// that just ended does, and the next look tells.
fn start(chaos: &mut Chaos, translator: &str, heap: u16, port: u16) -> Option<String> {
    let (least, most) = (format!("-J-Xms{heap}m"), format!("-J-Xmx{heap}m"));
    let port = port.to_string();
    let mut program = vec!["exec", "--detach", translator];
    program.extend(PROGRAM);
    program.extend([&least, &most, "-p", &port]);
    let started = chaos.stack.docker(&program);
    (!started.success).then(|| started.stderr.trim().to_owned())
}

/// Waits until the program on `port` listens, which it does once its whole heap
/// is written: the image's own health check knocks at it. Whether it did, within
/// [`QUICK`].
fn listens(chaos: &mut Chaos, translator: &str, port: u16) -> bool {
    let address = format!("127.0.0.1:{port}");
    let asked = Instant::now();
    while asked.elapsed() < QUICK {
        let knock = chaos.stack.docker(&[
            "exec",
            translator,
            "/usr/local/bin/afkfleet-translator",
            "healthcheck",
            &address,
        ]);
        if knock.success {
            return true;
        }
    }
    false
}

/// What [`fill`] saw.
struct Filled {
    /// Every look, for a failure's message.
    looks: Vec<String>,
    /// The MiB the translator's own Java held before the last program started,
    /// and the MiB that were left below the limit.
    java: u64,
    room: u64,
    /// How many programs the test started, the last one among them.
    programs: usize,
}

/// Fills the translator's container and waits until it ended, with a look at the
/// bots and at `others` after each program and while it waits. `since` is when
/// the test began, in Unix time.
async fn fill(
    chaos: &mut Chaos,
    translator: &str,
    others: &[String],
    before: &[String],
    since: i64,
) -> Filled {
    let began = Instant::now();
    let mut look = look_into(chaos, translator);
    let mut seen = vec![format!("0 s: {look:?}")];
    let (own, mut held) = look.java.expect("the translator's own Java runs");
    let mut room = LIMIT.saturating_sub(look.held);
    let mut ports = FIRST_PORT..;
    let mut asked = BTreeSet::new();
    let mut refused = Vec::new();
    let mut leapt: Option<Instant> = None;
    // Whether the last look found one of the test's programs gone, and the
    // translator's Java as it was.
    let mut instead = false;
    loop {
        if let (None, false, Some((_, java))) = (leapt, instead, look.java) {
            (held, room) = (java, LIMIT.saturating_sub(look.held));
            let heap = next_heap(room, java);
            let port = ports.next().unwrap();
            asked.insert(port);
            refused.extend(start(chaos, translator, heap, port));
            if heap == LEAP {
                leapt = Some(Instant::now());
            } else if !listens(chaos, translator, port) {
                seen.push(format!("port {port} didn't answer within {QUICK:?}"));
            }
        }
        look = look_into(chaos, translator);
        seen.push(format!("{} s: {look:?}", began.elapsed().as_secs()));
        assert_online(chaos, &format!("{seen:#?}")).await;
        assert_eq!(untouched(chaos, others), before, "{seen:#?}");
        if !look.runs() {
            return Filled {
                looks: seen,
                java: held,
                room,
                programs: asked.len(),
            };
        }
        let gone: Vec<&u16> = asked
            .iter()
            .filter(|port| !look.programs.contains_key(port))
            .collect();
        let again = !gone.is_empty() && look.java.is_some_and(|(pid, _)| pid == own);
        // Twice in a row: a list of processes is read one after the other.
        assert!(
            !(instead && again),
            "the test's own program ended, or never started, and the translator goes on: \
             port {gone:?}; refused by Docker: {refused:?}; out of memory, by Docker's word: \
             {:?}; {seen:#?}",
            out_of_memory(chaos, since)
        );
        instead = again;
        assert!(
            leapt.unwrap_or(began).elapsed() < SLOW,
            "{}: {seen:#?}",
            if look.held > LIMIT {
                "nothing bounds the translator's memory"
            } else {
                "the translator stands still below its limit, and nothing ended"
            }
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chaos_a_translator_out_of_memory_dies_alone_and_docker_starts_it_anew() {
    let mut chaos = Chaos::start_with_translator(PROJECT, 160).await;
    let _ = chaos.stack.docker(&["rm", "--force", NEIGHBOUR]);
    let _removed = RemovedOnDrop(NEIGHBOUR);
    let neighbour = chaos.stack.docker(&[
        "run",
        "--detach",
        "--name",
        NEIGHBOUR,
        "--network",
        "none",
        "--entrypoint",
        "sleep",
        &busybox_image(),
        "infinity",
    ]);
    assert!(neighbour.success, "{}", neighbour.stderr);
    chaos.write("BeforeTheMemory").await;
    let translator = chaos.stack.container("translator");
    let state = chaos
        .stack
        .docker(&["inspect", "--format", STATE, &translator]);
    assert_eq!(state.stdout.trim(), "running, healthy, 0 restarts");
    let mut others = vec![NEIGHBOUR.to_owned()];
    for service in ["server", "agent", "minecraft"] {
        others.push(chaos.stack.container(service));
    }
    others.push(chaos.second_container());
    let before = untouched(&mut chaos, &others);
    assert_online(&mut chaos, "before").await;
    let since = chrono::Utc::now().timestamp();

    let filled = fill(&mut chaos, &translator, &others, &before, since).await;

    let seen = &filled.looks;
    for look in seen {
        println!("MEMORY {look}");
    }
    // Docker starts it anew by itself, and it serves again.
    let compose = chaos.stack.compose.clone();
    until(
        &compose,
        "translator",
        "the translator is back",
        async || {
            let inspect = fleet_testkit::docker::docker(
                compose.dir(),
                &["inspect", "--format", STATE, &translator],
                QUICK,
            )
            .ok()?;
            (inspect.stdout.trim() == "running, healthy, 1 restarts").then_some(())
        },
    )
    .await;
    // It was the kernel that ended it, and it alone on the whole host.
    let log = chaos.stack.ok(
        &["logs", "--no-color", "--no-log-prefix", "translator"],
        QUICK,
    );
    assert!(
        log.contains("ERROR the translator was ended by signal 9"),
        "{seen:#?}:\n{log}"
    );
    let ended = until(
        &compose,
        "translator",
        "the kernel's word for it",
        async || {
            let ended = out_of_memory(&mut chaos, since);
            (!ended.is_empty()).then_some(ended)
        },
    )
    .await;
    assert_eq!(ended, [translator], "{seen:#?}");
    println!(
        "MEMORY the kernel ended the translator's own Java, which held {} MiB, with {} MiB left of \
         {LIMIT} for the last of the test's {} programs",
        filled.java, filled.room, filled.programs
    );
    // Nobody else noticed: the same containers, never started again, never
    // out of memory, as healthy as before.
    assert_eq!(untouched(&mut chaos, &others), before, "{seen:#?}");
    assert_online(&mut chaos, "after").await;
    assert_eq!(held(&chaos).await, (3, 0));

    chaos.after_the_fault().await;
    chaos.end().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However much the translator holds and a small program takes: the room
    /// before the leap is clearly less than the translator holds, and no small
    /// one reaches the limit.
    #[test]
    fn the_leap_never_becomes_the_largest_program() {
        for java in 250..=600 {
            for each in 60..=110 {
                // What a program holds of files is counted once: a little less
                // in sum than the translator's Java alone says.
                let mut held = java - 30;
                let mut programs = 0;
                while next_heap(LIMIT - held, java) == SMALL {
                    held += each;
                    programs += 1;
                    assert!(held < LIMIT, "{java} and {programs} times {each}: {held}");
                }

                let room = LIMIT - held;

                assert!(room <= java / 2, "{java} and {each}: {room}");
                assert!(held + u64::from(LEAP) > LIMIT + LIMIT / 4, "{held}");
            }
        }
    }

    #[test]
    fn what_docker_says_a_container_holds_is_read_in_mebibytes() {
        for (usage, holds) in [
            ("501.2MiB / 1GiB", Some(501)),
            ("1GiB / 1GiB", Some(1024)),
            ("1.5GiB / 15.18GiB", Some(1536)),
            ("1.021GiB / 15.18GiB", Some(1045)),
            ("0B / 0B", Some(0)),
            ("688KiB / 1GiB", Some(0)),
            ("-- / --", None),
            ("", None),
        ] {
            assert_eq!(mebibytes(usage), holds, "{usage}");
        }
    }

    #[test]
    fn the_translators_java_and_the_tests_programs_are_told_apart() {
        let top = "PID   RSS   COMMAND
12  2140   /usr/local/bin/afkfleet-translator run /opt/java/openjdk/bin/java -Xmx512M -jar x.jar
34  411640 /opt/java/openjdk/bin/java -Xmx512M -jar x.jar cli --bind-address 0.0.0.0:25568
56  160116 /opt/java/openjdk/bin/jwebserver -J-XX:+UseSerialGC -b 127.0.0.1 -d /tmp -J-Xms50m -J-Xmx50m -p 9001
78  1024   runc init
";

        assert_eq!(
            running(top),
            (Some((34, 401)), BTreeMap::from([(9001, 156)]))
        );
    }
}
