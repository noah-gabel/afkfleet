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
//! - **In a leap over the limit** ([`HEAPS`]): two small ones, then one that
//!   wants three times what is left. The kernel has nothing to give it and ends
//!   the largest program, which is the translator's own Java.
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
//! the test says how much the container holds.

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
/// The heaps of the programs the test starts, in MB. The translator's own Java
/// holds about 500 MB, and each program 60 MB beside its heap: after two of them
/// about 250 MB are left of the 1 GB, and the third wants 860.
const HEAPS: [u16; 3] = [100, 100, 800];
/// What each of them runs, beside its heap and its port.
const PROGRAM: [&str; 8] = [
    "/opt/java/openjdk/bin/jwebserver",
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

/// Fills the translator's container and waits until it ended, with a look at the bots and at `others` after each program and while
/// it waits. What it saw, for a failure's message: when, how much the container
/// held as Docker tells it, and the KiB of each program in it.
async fn fill(
    chaos: &mut Chaos,
    translator: &str,
    others: &[String],
    before: &[String],
) -> Vec<String> {
    let mut seen = Vec::new();
    let started = Instant::now();
    let mut heaps = HEAPS.iter().zip(9001_u16..);
    loop {
        if let Some((heap, port)) = heaps.next() {
            let (least, most) = (format!("-J-Xms{heap}m"), format!("-J-Xmx{heap}m"));
            let port = port.to_string();
            let mut program = vec!["exec", "--detach", translator];
            program.extend(PROGRAM);
            program.extend([&least, &most, "-p", &port]);
            // A container that just ended refuses it, which the state tells.
            chaos.stack.docker(&program);
        }
        // Read over a second or two, in which a program has its memory.
        let usage = chaos.stack.docker(&[
            "stats",
            "--no-stream",
            "--format",
            "{{.MemUsage}}",
            translator,
        ]);
        let top = chaos.stack.docker(&["top", translator, "-o", "pid,rss"]);
        let mut each: Vec<u64> = top
            .stdout
            .lines()
            .filter_map(|line| line.split_whitespace().nth(1)?.parse().ok())
            .collect();
        each.sort_unstable_by(|one, other| other.cmp(one));
        let state = chaos
            .stack
            .docker(&["inspect", "--format", STATE, translator]);
        let state = state.stdout.trim();
        seen.push(format!(
            "{} s: {} {each:?} {state}",
            started.elapsed().as_secs(),
            usage.stdout.trim()
        ));
        assert_online(chaos, &format!("{seen:#?}")).await;
        assert_eq!(untouched(chaos, others), before, "{seen:#?}");
        if !(state.starts_with("running,") && state.ends_with(" 0 restarts")) {
            break;
        }
        assert!(
            started.elapsed() < SLOW,
            "nothing bounds the translator's memory: {seen:#?}"
        );
    }
    seen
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

    let seen = fill(&mut chaos, &translator, &others, &before).await;

    println!("MEMORY {seen:#?}");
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
    // Nobody else noticed: the same containers, never started again, never
    // out of memory, as healthy as before.
    assert_eq!(untouched(&mut chaos, &others), before, "{seen:#?}");
    assert_online(&mut chaos, "after").await;
    assert_eq!(held(&chaos).await, (3, 0));

    chaos.after_the_fault().await;
    chaos.end().await;
}
