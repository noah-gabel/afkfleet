//! Batches of shift-clicks on the Paper harness (Plan.md P17.25;
//! ADR-0058): a level-3 script of the test's own, saved through the API,
//! sent to the real agent and judged by the harness's records of each move,
//! read on the server: when its packet arrived, the state it carried and
//! the tick it was handled in.
//!
//! **A group of moves is what the bot sends in one go,** and its own lines
//! say how many that were ([`sent_batches`]). When the packets arrived can't
//! say it alone: the machine pauses now and then, and a batch sent at once
//! then arrives in two parts, or two groups nearly together. So the arrivals
//! are held only to what one pause leaves of them. The server's tick says
//! even less: Paper takes about half a millisecond a click here, so a batch
//! of 36 that arrived within 3 ms is handled across two ticks.
//!
//! - **A full inventory at once:** 36 stacks of wheat go into the sell
//!   screen as one batch, one group, with one fate (S1, S2), and the server
//!   has nothing to put right.
//! - **Paced:** at 10 a tick, the moves go out as 10, 10, 10 and 6 together,
//!   the first ten at once and each later group a tick or more after the one
//!   before (S4).
//! - **What a batch leaves:** stacks of other items, and of the same item
//!   with other components, stay where they are (S2).
//! - **Back and forth:** batches of 36 sent as often as the click limit lets
//!   them, for 15 seconds, never get the bot kicked, and never pass the rate
//!   S6 promises (at most 36 moves a 185 ms).

use core::time::Duration;
use fleet_core::id::ModeId;
use fleet_core::script::ScriptDraft;
use serde_json::{Value, json};

use crate::harness::agent::Agent;
use crate::harness::paper::{Paper, Record, items, of_kind};
use crate::harness::server::ServerOptions;
use crate::harness::world::World;
use crate::slow_scripts::{entries, request, until_logged};

use super::{
    NAME, agent, fits, give, on_paper, online_state, quiet, rcon, scripted_bot, state,
    until_records, world,
};

/// The targets of fleet-mc's lines about what it sends onto a screen.
const MENU_LINES: &str = "fleet_mc::menu=debug";
/// Its line for an action, with its `kind` and how many `packets` of it went
/// out together: for a batch, its first group. fleet-mc's own tests hold
/// what both lines say to what was sent.
const ACTION: &str = "an action onto the screen";
/// Its line for each later group of a batch, with how many `moves` it had.
const LATER_GROUP: &str = "a group of a batch's moves";

/// The sell screen's title.
const SELL: &str = "Sell Items";
/// A Turtle Master potion of each strength, in the game's syntax.
const TURTLE: &str = "minecraft:potion[potion_contents={potion:\"minecraft:turtle_master\"}]";
const LONG_TURTLE: &str =
    "minecraft:potion[potion_contents={potion:\"minecraft:long_turtle_master\"}]";
/// A Turtle Master potion with a name of its own: the same item with one
/// more component.
const NAMED_TURTLE: &str =
    "minecraft:potion[potion_contents={potion:\"minecraft:turtle_master\"},custom_name=\"Kept\"]";

/// A batch of the stacks like the one in `slot`, `pace` after it (`""`, or
/// `", 10"`), a quarter second after the sell screen opens; and its fate.
fn once(slot: u16, pace: &str) -> String {
    format!(
        "fn on_menu_open() {{
    if menu.title == \"{SELL}\" {{
        timer.after(250, \"batch\");
    }}
}}

fn on_timer(name) {{
    let sent = menu.shift_click_all({slot}{pace});
    log.info(`sent ok=${{sent.ok}} reason=${{sent.reason}}`);
}}

fn on_click(result) {{
    log.info(`fate ok=${{result.ok}} reason=${{result.reason}} slot=${{result.slot}}`);
}}
"
    )
}

/// Wheat into the sell screen and back, a batch of every stack each way, as
/// often as the click limit lets it: a try every 50 ms, from five timers a
/// fifth of 250 ms apart. Only a fate that isn't `ok` is logged: a script
/// has 20 lines a minute.
const BACK_AND_FORTH: &str = "fn on_menu_open() {
    if menu.title == \"Sell Items\" {
        timer.after(250, \"a0\");
        timer.after(300, \"b0\");
        timer.after(350, \"c0\");
        timer.after(400, \"d0\");
        timer.after(450, \"e0\");
    }
}

fn on_timer(name) {
    switch name {
        \"a0\" => timer.every(250, \"a\"),
        \"b0\" => timer.every(250, \"b\"),
        \"c0\" => timer.every(250, \"c\"),
        \"d0\" => timer.every(250, \"d\"),
        \"e0\" => timer.every(250, \"e\"),
    }
    if !menu.open || menu.title != \"Sell Items\" {
        return;
    }
    let own = menu.find(\"minecraft:wheat\");
    if own == () {
        menu.shift_click_all(54);
    } else {
        menu.shift_click_all(own);
    }
}

fn on_click(result) {
    if !result.ok {
        log.info(`fate ${result.reason}`);
    }
}
";

/// A scripted mode `name` of the Owner's with `source`; the server stamps
/// its level.
async fn mode(world: &World, name: &str, source: String) -> ModeId {
    let draft = ScriptDraft {
        api: 3,
        source,
        leash: 8,
        tool_guard: 2,
        block_guard: Vec::new(),
        messages: Vec::new(),
        patterns: Vec::new(),
        signs: Vec::new(),
    };
    world.owner.scripted_mode(name, request(draft)).await.id
}

/// The bot's moves on the sell screen, in the order the server handled
/// them.
fn moves(records: &[Record]) -> Vec<&Record> {
    of_kind(records, "click", NAME)
        .into_iter()
        .filter(|click| click.get("screen") == Some(SELL))
        .collect()
}

/// The raw slots `moves` clicked.
fn raws(moves: &[&Record]) -> Vec<i64> {
    moves
        .iter()
        .filter_map(|click| click.number("raw"))
        .collect()
}

/// `moves` in runs of the same `key` (the server's `tick`), as (value, how
/// many).
fn runs(moves: &[&Record], key: &str) -> Vec<(i64, usize)> {
    let mut runs: Vec<(i64, usize)> = Vec::new();
    for value in moves.iter().filter_map(|click| click.number(key)) {
        match runs.last_mut() {
            Some((last, count)) if *last == value => *count += 1,
            _ => runs.push((value, 1)),
        }
    }
    runs
}

/// The batches the bot sent, each as the sizes of its groups, by its own
/// `lines` ([`ACTION`], [`LATER_GROUP`]).
fn sent_batches(lines: &[Value]) -> Vec<Vec<u64>> {
    let text = |line: &Value, key| line.get(key).and_then(Value::as_str).map(str::to_owned);
    let number = |line: &Value, key| {
        line.get(key)
            .and_then(Value::as_u64)
            .unwrap_or_else(|| panic!("no {key} in {line}"))
    };
    let mut batches: Vec<Vec<u64>> = Vec::new();
    for line in lines {
        match text(line, "message").as_deref() {
            Some(ACTION) if text(line, "kind").as_deref() == Some("shift_click_all") => {
                batches.push(vec![number(line, "packets")]);
            }
            Some(LATER_GROUP) => {
                let moves = number(line, "moves");
                let batch = batches.last_mut().expect("a batch's first group");
                batch.push(moves);
            }
            _ => {}
        }
    }
    batches
}

/// A wait between two packets of one group longer than this is a pause of
/// the machine's: a group's packets arrive within 3 ms here. Two groups have
/// come as near each other as 33 ms, and a pause has split one by 26 ms, so
/// no length tells a pause from the bot's wait between two groups.
const PAUSE: i64 = 15_000_000;

/// How many pauses lie between the moves that arrived at `arrivals` (in
/// nanoseconds).
fn pauses(arrivals: &[i64]) -> usize {
    arrivals
        .windows(2)
        .filter(|pair| pair[1] - pair[0] > PAUSE)
        .count()
}

/// Whether the bot `sent` a full inventory as one batch of one group, which
/// then arrived at `arrivals` (in nanoseconds); or why not.
///
/// The bot says what it sent. The server's end of it is held to what one
/// pause leaves, so a batch that something under the bot's lines spread over
/// ticks is still seen.
fn at_once(sent: &[Vec<u64>], arrivals: &[i64]) -> Result<(), String> {
    if sent != [[36]] {
        return Err(format!("sent as {sent:?}"));
    }
    let pauses = pauses(arrivals);
    if arrivals.len() != 36 || pauses > 1 {
        return Err(format!("{pauses} pauses between {} moves", arrivals.len()));
    }
    Ok(())
}

/// How long after its first group a batch in four groups must bring its
/// fourth, at least. The bot sends each group 50 ms after the one before at
/// least, so the fourth goes out 150 ms after the first; a stall of 50 ms,
/// of the way there or of the server's network thread, can hold the first
/// one's arrival back and not the fourth's, which leaves 100. A batch sent
/// at once brings all its moves within 3 ms or so.
const FOURTH_AFTER_FIRST_MS: i64 = 100;

/// Where moves that arrived at `arrivals` (in nanoseconds) fall into
/// `groups` groups: the first move of each. The groups part at the longest
/// waits between two moves, however long those are: a stall that brings two
/// groups nearer each other mostly leaves the wait between them longer than
/// one inside a group.
fn starts_of(arrivals: &[i64], groups: usize) -> Vec<usize> {
    let mut waits: Vec<(i64, usize)> = arrivals
        .windows(2)
        .zip(1..)
        .map(|(pair, next)| (pair[1] - pair[0], next))
        .collect();
    waits.sort_unstable_by_key(|(wait, _)| core::cmp::Reverse(*wait));
    let mut starts: Vec<usize> = core::iter::once(0)
        .chain(waits.into_iter().map(|(_, next)| next))
        .take(groups)
        .collect();
    starts.sort_unstable();
    starts
}

/// Whether the bot `sent` a full inventory 10 a tick, as groups of 10, 10,
/// 10 and 6, which then arrived spread over ticks at `arrivals` (in
/// nanoseconds); or why not.
///
/// A stall that begins inside a group splits it and eats the wait behind it.
/// So the arrivals may show one of the three later groups elsewhere, and no
/// more.
fn at_10_a_tick(sent: &[Vec<u64>], arrivals: &[i64]) -> Result<(), String> {
    if sent != [[10, 10, 10, 6]] {
        return Err(format!("sent as {sent:?}"));
    }
    let starts = starts_of(arrivals, 4);
    let in_place = [10, 20, 30]
        .iter()
        .filter(|start| starts.contains(start))
        .count();
    if arrivals.len() != 36 || in_place < 2 {
        return Err(format!(
            "{} moves arrived in groups from {starts:?}",
            arrivals.len()
        ));
    }
    let span = (arrivals[30] - arrivals[0]) / 1_000_000;
    if span < FOURTH_AFTER_FIRST_MS {
        return Err(format!(
            "the fourth group arrived {span} ms after the first"
        ));
    }
    Ok(())
}

/// Whether the bot `sent` batches of 36 at once alone, and `moves`, as (raw
/// slot, arrival in nanoseconds), are those batches, into the screen and
/// back in turn: the waits between them in whole milliseconds, or why not.
/// The last batch may still be on its way into the server's log.
///
/// The batches are told apart by their size and their way, never by a wait.
/// Something under the bot's lines that spreads a batch out spreads each of
/// them, and a pause only one now and then: most arrive without any.
fn back_and_forth(sent: &[Vec<u64>], moves: &[(i64, i64)]) -> Result<Vec<i64>, String> {
    let (batches, _on_its_way) = moves.as_chunks::<36>();
    if sent.len() < batches.len() || sent.iter().any(|batch| *batch != [36]) {
        return Err(format!("sent as {sent:?}, and {} arrived", batches.len()));
    }
    // `None` for a batch that went both ways.
    let into: Vec<Option<bool>> = batches
        .iter()
        .map(|batch| {
            let into = batch.iter().filter(|(raw, _)| *raw >= 54).count();
            [(36, true), (0, false)]
                .into_iter()
                .find_map(|(all, way)| (into == all).then_some(way))
        })
        .collect();
    if into.contains(&None) || into.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(format!("batches that went {into:?}"));
    }
    let whole = batches
        .iter()
        .filter(|batch| pauses(&batch.map(|(_, arrived)| arrived)) == 0)
        .count();
    if whole * 2 <= batches.len() {
        return Err(format!(
            "only {whole} of {} batches arrived without a pause",
            batches.len()
        ));
    }
    Ok(batches
        .windows(2)
        .map(|pair| (pair[1][0].1 - pair[0][35].1) / 1_000_000)
        .collect())
}

/// Asserts every move carried the state the window had when the server
/// handled it: none was put right, so none changed the state.
fn each_on_the_windows_state(moves: &[&Record]) {
    for click in moves {
        assert!(click.get("sent").is_some(), "{click:?}");
        assert_eq!(click.get("sent"), click.get("state"), "{click:?}");
    }
}

/// Asserts every move was a shift-click the server let through.
fn shift_clicks_let_through(moves: &[&Record]) {
    for click in moves {
        assert_eq!(click.get("click"), Some("SHIFT_LEFT"), "{click:?}");
        assert_eq!(click.get("cancelled"), Some("false"), "{click:?}");
    }
}

/// How many of the script's lines hold `holding`.
fn lines(world: &World, holding: &str) -> usize {
    entries(world, "Line", holding)
}

/// A world whose log has the bot's own lines about what it sends onto a
/// screen too.
async fn hearing_the_bot() -> World {
    World::hearing(ServerOptions::default(), MENU_LINES).await
}

/// The batches the bot sent so far ([`sent_batches`]).
fn sent_by_the_bot(world: &World) -> Vec<Vec<u64>> {
    sent_batches(&world.logs.buffer().json_lines().expect("JSON lines"))
}

/// When each of `moves`' packets arrived, in nanoseconds.
fn arrivals(moves: &[&Record]) -> Vec<i64> {
    moves
        .iter()
        .map(|click| click.number("arrived").expect("when the packet arrived"))
        .collect()
}

/// The five longest waits between two of `arrivals`, in microseconds.
fn longest_waits(arrivals: &[i64]) -> Vec<i64> {
    let mut waits: Vec<i64> = arrivals
        .windows(2)
        .map(|pair| (pair[1] - pair[0]) / 1_000)
        .collect();
    waits.sort_unstable_by_key(|wait| core::cmp::Reverse(*wait));
    waits.truncate(5);
    waits
}

// --- A full inventory, at once and paced ---

const ONCE_STEPS: Duration = Duration::from_secs(150);
const _: () = assert!(fits(ONCE_STEPS));

#[tokio::test]
async fn slow_a_full_inventory_of_wheat_goes_into_the_sell_screen_as_one_batch_with_one_fate() {
    on_paper(hearing_the_bot().await, ONCE_STEPS, |world, paper| async move {
        let (agent, seen) = full_inventory_into_the_sell_screen(&world, &paper, "").await;
        let moved = moves(&seen);

        let sent = sent_by_the_bot(&world);
        let arrivals = arrivals(&moved);
        eprintln!(
            "ONCE sent {sent:?}, server ticks {:?}; the longest waits between two moves, in µs: {:?}",
            runs(&moved, "tick"),
            longest_waits(&arrivals)
        );
        assert_eq!(at_once(&sent, &arrivals), Ok(()), "{arrivals:?}");
        (agent, ())
    })
    .await;
}

#[tokio::test]
async fn slow_a_batch_at_10_a_tick_reaches_the_server_10_moves_at_a_time_over_ticks() {
    on_paper(hearing_the_bot().await, ONCE_STEPS, |world, paper| async move {
        let (agent, seen) = full_inventory_into_the_sell_screen(&world, &paper, ", 10").await;
        let moved = moves(&seen);

        let sent = sent_by_the_bot(&world);
        let arrivals = arrivals(&moved);
        eprintln!(
            "PACED sent {sent:?}, server ticks {:?}; the longest waits between two moves, in µs: {:?}",
            runs(&moved, "tick"),
            longest_waits(&arrivals)
        );
        assert_eq!(at_10_a_tick(&sent, &arrivals), Ok(()), "{arrivals:?}");
        (agent, ())
    })
    .await;
}

/// 35 stacks of wheat and one of 60 in the bot's 36 slots, the sell screen
/// opened, and the script's batch from the first of them, `pace` after it:
/// asserts the batch moved every stack, the clicked one first, and was
/// answered with one fate; returns the records that saw it.
async fn full_inventory_into_the_sell_screen(
    world: &World,
    paper: &Paper,
    pace: &str,
) -> (Agent, Vec<Record>) {
    let agent = agent(world).await;
    let mode = mode(world, "Batch", once(54, pace)).await;
    scripted_bot(world, paper, &agent, mode, 1).await;
    let gave = rcon(paper, &format!("give {NAME} minecraft:wheat 2300")).await;
    assert!(!gave.contains("rror") && !gave.contains("nknown"), "{gave}");
    assert_eq!(
        items(&state(paper, NAME).await).get("minecraft:wheat"),
        Some(&2300)
    );

    assert_eq!(
        rcon(paper, &format!("harness open {NAME} sell")).await,
        "opened"
    );
    until_logged(world, "Line", "fate ", 1).await;
    let seen = until_records(world, paper, "the batch's 36 moves", |records| {
        moves(records).len() >= 36
    })
    .await;
    let after = state(paper, NAME).await;

    let moved = moves(&seen);
    assert_eq!(raws(&moved), (54..=89).collect::<Vec<_>>());
    shift_clicks_let_through(&moved);
    each_on_the_windows_state(&moved);
    assert_eq!(items(&after).get("minecraft:wheat"), None, "{after:?}");
    assert_eq!(after.get("screen"), Some(SELL));
    assert_eq!(lines(world, "sent ok=true reason="), 1);
    assert_eq!(lines(world, "fate ok=true reason= slot=54"), 1);
    assert_eq!(lines(world, "fate "), 1);
    quiet(paper, &[]).await;
    (agent, seen)
}

// --- What a batch leaves ---

#[tokio::test]
async fn slow_a_batch_leaves_other_items_and_the_same_item_with_other_components() {
    on_paper(world().await, ONCE_STEPS, |world, paper| async move {
        let agent = agent(&world).await;
        // The clicked potion is in the hotbar's first slot, raw 81.
        let mode = mode(&world, "Batch", once(81, "")).await;
        scripted_bot(&world, &paper, &agent, mode, 1).await;
        // Like it: the hotbar's first and last, and three of the inventory's
        // 27 (raw 54 + n). Not like it: one with a name, one of another
        // strength, wheat and a pickaxe.
        for (slot, item) in [
            ("hotbar.0", TURTLE),
            ("inventory.0", TURTLE),
            ("inventory.5", TURTLE),
            ("inventory.26", TURTLE),
            ("hotbar.8", TURTLE),
            ("inventory.10", NAMED_TURTLE),
            ("inventory.11", LONG_TURTLE),
            ("inventory.12", "minecraft:wheat 16"),
            ("hotbar.4", "minecraft:diamond_pickaxe"),
        ] {
            give(&paper, NAME, slot, item).await;
        }

        assert_eq!(
            rcon(&paper, &format!("harness open {NAME} sell")).await,
            "opened"
        );
        until_logged(&world, "Line", "fate ", 1).await;
        let seen = until_records(&world, &paper, "the batch's 5 moves", |records| {
            moves(records).len() >= 5
        })
        .await;
        let after = state(&paper, NAME).await;

        let moved = moves(&seen);
        // The clicked slot first, then the others by slot number.
        assert_eq!(raws(&moved), [81, 54, 59, 80, 89]);
        shift_clicks_let_through(&moved);
        each_on_the_windows_state(&moved);
        let left = items(&after);
        assert_eq!(
            left.get("minecraft:potion:turtle_master"),
            Some(&1),
            "{after:?}"
        );
        assert_eq!(left.get("minecraft:potion:long_turtle_master"), Some(&1));
        assert_eq!(left.get("minecraft:wheat"), Some(&16));
        assert_eq!(left.get("minecraft:diamond_pickaxe"), Some(&1));
        assert_eq!(lines(&world, "fate ok=true reason= slot=81"), 1);
        assert_eq!(lines(&world, "fate "), 1);
        quiet(&paper, &[]).await;
        (agent, ())
    })
    .await;
}

// --- Back and forth ---

/// How long the batches go back and forth.
const BACK_AND_FORTH_FOR: Duration = Duration::from_secs(15);
const BACK_AND_FORTH_STEPS: Duration = Duration::from_secs(180);
const _: () = assert!(fits(BACK_AND_FORTH_STEPS));
/// Paper's packet limiter's window (its defaults: a kick above 500 packets
/// a second over 7 seconds; ADR-0058, S6).
const LIMITER_WINDOW: Duration = Duration::from_secs(7);
/// The most moves S6 lets into the limiter's window: 36 each 185 ms, and up
/// to three batches more where a batch's job and its packets' way to the
/// server shift it by a frame.
const MOST_MOVES_A_WINDOW: usize = (7_000 / 185 + 3) * 36;

#[tokio::test]
async fn slow_batches_of_36_back_and_forth_as_fast_as_the_click_limit_allows_never_get_the_bot_kicked()
 {
    on_paper(
        hearing_the_bot().await,
        BACK_AND_FORTH_STEPS,
        |world, paper| async move {
            let agent = agent(&world).await;
            let mode = mode(&world, "Back and forth", BACK_AND_FORTH.to_owned()).await;
            scripted_bot(&world, &paper, &agent, mode, 1).await;
            let gave = rcon(&paper, &format!("give {NAME} minecraft:wheat 2304")).await;
            assert!(!gave.contains("rror") && !gave.contains("nknown"), "{gave}");

            assert_eq!(rcon(&paper, &format!("harness open {NAME} sell")).await, "opened");
            let seen = until_records(
                &world,
                &paper,
                "15 seconds of batches",
                |records| {
                    let moved = moves(records);
                    let span = moved
                        .first()
                        .zip(moved.last())
                        .and_then(|(first, last)| {
                            Some(last.number("nanos")? - first.number("nanos")?)
                        });
                    span.is_some_and(|nanos| {
                        u128::try_from(nanos).unwrap_or(0) >= BACK_AND_FORTH_FOR.as_nanos()
                    })
                },
            )
            .await;
            quiet(&paper, &[]).await;
            assert!(online_state(&paper, NAME).await.is_some(), "the bot is online");

            let moved = moves(&seen);
            shift_clicks_let_through(&moved);
            each_on_the_windows_state(&moved);
            let raws_and_arrivals: Vec<(i64, i64)> =
                raws(&moved).into_iter().zip(arrivals(&moved)).collect();
            let gaps = back_and_forth(&sent_by_the_bot(&world), &raws_and_arrivals);
            let mut gaps = gaps.unwrap_or_else(|why| panic!("{why}"));
            assert_eq!(lines(&world, "fate "), 0, "every batch's fate was ok");

            let nanos: Vec<i64> = moved
                .iter()
                .filter_map(|click| click.number("nanos"))
                .collect();
            let window = i64::try_from(LIMITER_WINDOW.as_nanos()).expect("7 s in nanoseconds");
            let most = nanos
                .iter()
                .enumerate()
                .map(|(from, start)| {
                    nanos
                        .get(from..)
                        .unwrap_or_default()
                        .iter()
                        .take_while(|at| **at - start < window)
                        .count()
                })
                .max()
                .unwrap_or(0);
            let span = nanos.last().zip(nanos.first()).map_or(1, |(last, first)| last - first);
            let a_second = |count: usize| i64::try_from(count).expect("a count") * 1_000_000_000 / span.max(1);
            gaps.sort_unstable();
            eprintln!(
                "BACK AND FORTH {} batches, {} moves in {} ms: {} moves a second and {} batches a minute; at most {most} moves in {LIMITER_WINDOW:?}; ms between batches' arrivals: min {:?} median {:?} max {:?}",
                gaps.len() + 1,
                moved.len(),
                span / 1_000_000,
                a_second(moved.len()),
                a_second((gaps.len() + 1) * 60),
                gaps.first(),
                gaps.get(gaps.len() / 2),
                gaps.last(),
            );
            assert!(
                most <= MOST_MOVES_A_WINDOW,
                "{most} moves in {LIMITER_WINDOW:?}, more than S6's {MOST_MOVES_A_WINDOW}"
            );
            (agent, ())
        },
    )
    .await;
}

// --- How a batch is told from another, on lines and arrivals of the test's own ---

/// Arrivals of groups of `sizes` moves, `apart` ms after one another, the
/// moves of one 50 µs apart: what the bot sends, as it leaves.
fn left(sizes: &[i64], apart: i64) -> Vec<i64> {
    sizes
        .iter()
        .zip(0..)
        .flat_map(|(size, group)| (0..*size).map(move |n| group * apart * 1_000_000 + n * 50_000))
        .collect()
}

/// `arrivals` with everything that would come in the `lasting` ms after
/// `from` µs held up until they're over, then 20 µs apart.
fn paused(arrivals: Vec<i64>, from: i64, lasting: i64) -> Vec<i64> {
    let from = from * 1_000;
    let mut ready = from + lasting * 1_000_000;
    arrivals
        .into_iter()
        .map(|arrival| {
            if arrival < from || arrival >= ready {
                return arrival;
            }
            ready += 20_000;
            ready
        })
        .collect()
}

/// [`paused`] for 50 ms after `from` ms.
fn stalled(arrivals: Vec<i64>, from: i64) -> Vec<i64> {
    paused(arrivals, from * 1_000, 50)
}

/// A line of the bot's for a batch's first group, as the log has it.
fn first_group(packets: u64) -> Value {
    json!({"message": ACTION, "kind": "shift_click_all", "slot": "Some(54)", "packets": packets})
}

/// A line of the bot's for a batch's later group, as the log has it.
fn later_group(moves: u64, left: u64) -> Value {
    json!({"message": LATER_GROUP, "moves": moves, "left": left})
}

#[test]
fn a_batch_is_its_first_groups_line_and_each_later_groups_after_it() {
    let lines = [
        json!({"message": "connected"}),
        // A click of another kind.
        json!({"message": ACTION, "kind": "shift_click", "slot": "Some(3)", "packets": 1}),
        first_group(36),
        first_group(10),
        later_group(10, 16),
        json!({"message": "the bot's mode sent chat", "moves": 9}),
        later_group(10, 6),
        later_group(6, 0),
        first_group(5),
    ];

    assert_eq!(
        sent_batches(&lines),
        [vec![36], vec![10, 10, 10, 6], vec![5]]
    );
}

/// When the 36 moves of a batch the bot sent at once arrived in a CI run
/// (2027-01-01), in nanoseconds after the first: the machine paused for
/// 26 ms before the 21st.
const A_PAUSE_IN_CI: [i64; 36] = [
    0, 115_781, 2_308_031, 2_394_689, 2_457_882, 2_513_795, 2_566_934, 2_623_437, 2_676_015,
    2_723_685, 2_770_855, 2_822_802, 2_871_454, 3_063_377, 3_122_555, 3_171_066, 3_232_307,
    3_286_777, 3_339_585, 3_391_011, 29_514_163, 29_601_702, 29_661_921, 29_712_276, 29_756_741,
    29_801_367, 29_843_930, 29_893_503, 29_939_461, 29_998_779, 30_050_075, 30_096_914, 30_151_415,
    30_194_759, 30_248_909, 30_377_819,
];

#[rstest::rstest]
#[case::as_it_left(left(&[36], 0))]
#[case::with_cis_pause(A_PAUSE_IN_CI.to_vec())]
#[case::held_up_whole(stalled(left(&[36], 0), 0))]
#[case::a_pause_behind_the_first_move(paused(left(&[36], 0), 10, 400))]
fn a_batch_sent_at_once_is_known_though_the_machine_paused(#[case] arrivals: Vec<i64>) {
    assert_eq!(at_once(&[vec![36]], &arrivals), Ok(()), "{arrivals:?}");
}

/// A bot that sends two groups says so itself, however near each other they
/// arrived; and a batch that something under its lines spread out arrives
/// in more parts than one pause makes.
#[rstest::rstest]
#[case::two_groups(vec![vec![20, 16]], left(&[20, 16], 50), "sent as [[20, 16]]")]
#[case::two_groups_33_ms_apart(vec![vec![20, 16]], left(&[20, 16], 33), "sent as [[20, 16]]")]
#[case::two_groups_that_arrived_together(
    vec![vec![20, 16]],
    stalled(left(&[20, 16], 50), 0),
    "sent as [[20, 16]]"
)]
#[case::two_groups_that_arrived_as_cis_one(vec![vec![20, 16]], A_PAUSE_IN_CI.to_vec(), "sent as [[20, 16]]")]
#[case::ten_a_tick(vec![vec![10, 10, 10, 6]], left(&[10, 10, 10, 6], 50), "sent as [[10, 10, 10, 6]]")]
#[case::two_batches(vec![vec![20], vec![16]], left(&[36], 0), "sent as [[20], [16]]")]
#[case::nothing_heard_of_the_bot(vec![], left(&[36], 0), "sent as []")]
#[case::spread_out_under_the_bots_lines(
    vec![vec![36]],
    left(&[10, 10, 10, 6], 50),
    "3 pauses between 36 moves"
)]
#[case::a_move_too_few(vec![vec![36]], left(&[35], 0), "0 pauses between 35 moves")]
fn a_batch_sent_otherwise_isnt_one_sent_at_once(
    #[case] sent: Vec<Vec<u64>>,
    #[case] arrivals: Vec<i64>,
    #[case] why: &str,
) {
    assert_eq!(at_once(&sent, &arrivals), Err(why.to_owned()));
}

#[rstest::rstest]
#[case::as_it_left(left(&[10, 10, 10, 6], 50))]
#[case::ticks_that_lag(left(&[10, 10, 10, 6], 400))]
#[case::the_first_group_held_up(stalled(left(&[10, 10, 10, 6], 50), -2))]
#[case::the_second_held_up(stalled(left(&[10, 10, 10, 6], 50), 48))]
#[case::the_third_held_up(stalled(left(&[10, 10, 10, 6], 50), 98))]
#[case::the_last_held_up(stalled(left(&[10, 10, 10, 6], 50), 148))]
#[case::cis_pause_inside_the_first(paused(left(&[10, 10, 10, 6], 50), 220, 26))]
#[case::cis_pause_inside_the_second(paused(left(&[10, 10, 10, 6], 50), 50_220, 26))]
#[case::cis_pause_inside_the_last(paused(left(&[10, 10, 10, 6], 50), 150_120, 26))]
#[case::a_stall_from_inside_one_into_the_next(paused(left(&[10, 10, 10, 6], 50), 50_220, 50))]
fn a_batch_at_10_a_tick_is_known_though_a_stall_of_50_ms_holds_a_group_up(
    #[case] arrivals: Vec<i64>,
) {
    assert_eq!(
        at_10_a_tick(&[vec![10, 10, 10, 6]], &arrivals),
        Ok(()),
        "{arrivals:?}"
    );
}

/// By the bot's own lines, and by the arrivals where the lines say otherwise.
#[rstest::rstest]
#[case::all_at_once(&[36], left(&[36], 0), "sent as [[36]]")]
#[case::all_at_once_behind_a_stall(&[36], stalled(left(&[36], 0), 0), "sent as [[36]]")]
#[case::groups_of_another_size(&[12, 12, 12], left(&[12, 12, 12], 50), "sent as [[12, 12, 12]]")]
#[case::a_move_a_tick(&[1; 36], left(&[1; 36], 50), "sent as [[1, 1, ")]
#[case::a_group_too_few(&[10, 10, 10], left(&[10, 10, 10], 50), "sent as [[10, 10, 10]]")]
#[case::arrived_at_once(&[10, 10, 10, 6], left(&[36], 0), "36 moves arrived in groups from")]
#[case::arrived_in_groups_of_another_size(
    &[10, 10, 10, 6],
    left(&[12, 12, 12], 50),
    "36 moves arrived in groups from"
)]
#[case::arrived_a_move_a_tick(
    &[10, 10, 10, 6],
    // Each wait a little longer than the one before: no two are the same.
    (0..36).map(|n| n * 50_000_000 + n * n * 1_000).collect(),
    "36 moves arrived in groups from"
)]
#[case::a_group_lost(&[10, 10, 10, 6], left(&[10, 10, 10], 50), "30 moves arrived in groups from")]
#[case::groups_with_no_tick_between_them(
    &[10, 10, 10, 6],
    left(&[10, 10, 10, 6], 5),
    "the fourth group arrived 15 ms after the first"
)]
fn a_batch_sent_otherwise_isnt_one_at_10_a_tick(
    #[case] sent: &[u64],
    #[case] arrivals: Vec<i64>,
    #[case] why: &str,
) {
    let refused = at_10_a_tick(&[sent.to_vec()], &arrivals).unwrap_err();

    assert!(refused.starts_with(why), "{refused}");
}

/// Moves of `batches` batches, 200 ms after one another, into the screen and
/// back in turn, each arriving as `arrivals` says of its number.
fn to_and_fro(batches: i64, arrivals: impl Fn(i64) -> Vec<i64>) -> Vec<(i64, i64)> {
    (0..batches)
        .flat_map(|batch| {
            let first = if batch % 2 == 0 { 54 } else { 0 };
            (first..)
                .zip(arrivals(batch))
                .map(move |(raw, at)| (raw, batch * 200_000_000 + at))
        })
        .collect()
}

#[test]
fn batches_back_and_forth_are_told_apart_though_the_machine_paused_in_some() {
    let moves = to_and_fro(9, |batch| match batch {
        2 | 5 => A_PAUSE_IN_CI.to_vec(),
        // Two pauses in one.
        7 => paused(paused(left(&[36], 0), 400, 20), 20_500, 20),
        _ => left(&[36], 0),
    });
    let on_its_way = moves.len() - 20;

    let gaps = back_and_forth(&vec![vec![36]; 9], &moves[..on_its_way]);

    // Seven gaps between the eight batches that arrived whole.
    let gaps = gaps.unwrap();
    assert_eq!(gaps.len(), 7, "{gaps:?}");
    assert!(gaps.iter().all(|gap| (150..200).contains(gap)), "{gaps:?}");
}

#[rstest::rstest]
#[case::each_in_two_groups(
    vec![vec![20, 16]; 4],
    to_and_fro(4, |_| left(&[20, 16], 50)),
    "sent as [[20, 16], [20, 16], "
)]
#[case::one_in_two_groups_that_arrived_together(
    vec![vec![36], vec![20, 16], vec![36], vec![36]],
    to_and_fro(4, |_| left(&[36], 0)),
    "sent as [[36], [20, 16], "
)]
#[case::fewer_heard_of_than_arrived(
    vec![vec![36]; 3],
    to_and_fro(4, |_| left(&[36], 0)),
    "sent as [[36], [36], [36]], and 4 arrived"
)]
#[case::spread_out_under_the_bots_lines(
    vec![vec![36]; 4],
    to_and_fro(4, |_| left(&[18, 18], 50)),
    "only 0 of 4 batches arrived without a pause"
)]
#[case::one_that_moved_a_stack_less(
    vec![vec![36]; 4],
    to_and_fro(4, |batch| left(&[if batch == 1 { 35 } else { 36 }], 0)),
    "batches that went [Some(true), "
)]
#[case::one_that_went_both_ways(
    vec![vec![36]; 3],
    // Of the second only its first move is into the screen.
    (54..90).chain([54]).chain(0..35).chain(54..90).zip(left(&[36, 36, 36], 200)).collect(),
    "batches that went [Some(true), None, Some(true)]"
)]
#[case::two_the_same_way(
    vec![vec![36]; 2],
    (54..90).chain(54..90).zip(left(&[36, 36], 200)).collect(),
    "batches that went [Some(true), Some(true)]"
)]
fn batches_sent_otherwise_arent_ones_back_and_forth(
    #[case] sent: Vec<Vec<u64>>,
    #[case] moves: Vec<(i64, i64)>,
    #[case] why: &str,
) {
    let refused = back_and_forth(&sent, &moves).unwrap_err();

    assert!(refused.starts_with(why), "{refused}");
}
