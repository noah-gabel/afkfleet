//! Batches of shift-clicks on the Paper harness (Plan.md P17.25;
//! ADR-0058): a level-3 script of the test's own, saved through the API,
//! sent to the real agent and judged by the harness's records of each move,
//! read on the server: when its packet arrived, the state it carried and
//! the tick it was handled in.
//!
//! A group of moves is the packets that arrive together. The server's tick
//! doesn't say it: Paper takes about half a millisecond a click here, so a
//! batch of 36 that arrived within 3 ms is handled across two ticks.
//!
//! - **A full inventory at once:** 36 stacks of wheat go into the sell
//!   screen as one batch, one group, with one fate (S1, S2), and the server
//!   has nothing to put right.
//! - **Paced:** at 10 a tick, the moves arrive 10, 10, 10 and 6 together,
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

use crate::harness::agent::Agent;
use crate::harness::paper::{Paper, Record, items, of_kind};
use crate::harness::world::World;
use crate::slow_scripts::{entries, request, until_logged};

use super::{
    NAME, agent, fits, give, on_paper, online_state, quiet, rcon, scripted_bot, state,
    until_records, world,
};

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

/// Packets that arrive further apart than this are of two groups. A group's
/// arrive within 3 ms here, and the bot sends two groups 50 ms apart at
/// least; the way to the server has brought two groups' packets as close
/// as 33 ms (Docker Desktop's port forwarding, or a pause of the server's
/// network thread).
const APART: i64 = 15_000_000;

/// `moves` in the groups their packets arrived in, and the gaps between the
/// groups in whole milliseconds.
fn groups<'a>(moves: &[&'a Record]) -> (Vec<Vec<&'a Record>>, Vec<i64>) {
    let mut groups: Vec<Vec<&Record>> = Vec::new();
    let mut gaps = Vec::new();
    let mut last: Option<i64> = None;
    for click in moves {
        let arrived = click.number("arrived").expect("when the packet arrived");
        match (last, groups.last_mut()) {
            (Some(before), Some(group)) if arrived - before <= APART => group.push(click),
            _ => {
                if let Some(before) = last {
                    gaps.push((arrived - before) / 1_000_000);
                }
                groups.push(vec![click]);
            }
        }
        last = Some(arrived);
    }
    (groups, gaps)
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
/// groups closer than [`APART`] leaves the wait between them longer than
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

/// Whether moves that arrived at `arrivals` (in nanoseconds) are a full
/// inventory sent 10 a tick: groups of 10, 10, 10 and 6, spread over ticks;
/// or why not.
fn at_10_a_tick(arrivals: &[i64]) -> Result<(), String> {
    let starts = starts_of(arrivals, 4);
    if arrivals.len() != 36 || starts != [0, 10, 20, 30] {
        return Err(format!(
            "{} moves in groups from {starts:?}",
            arrivals.len()
        ));
    }
    let span = (arrivals[30] - arrivals[0]) / 1_000_000;
    if span < FOURTH_AFTER_FIRST_MS {
        return Err(format!("the fourth group {span} ms after the first"));
    }
    Ok(())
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

// --- A full inventory, at once and paced ---

const ONCE_STEPS: Duration = Duration::from_secs(150);
const _: () = assert!(fits(ONCE_STEPS));

#[tokio::test]
async fn slow_a_full_inventory_of_wheat_goes_into_the_sell_screen_as_one_batch_with_one_fate() {
    on_paper(world().await, ONCE_STEPS, |world, paper| async move {
        let (agent, seen) = full_inventory_into_the_sell_screen(&world, &paper, "").await;
        let moved = moves(&seen);

        let (groups, _) = groups(&moved);
        eprintln!("ONCE server ticks {:?}", runs(&moved, "tick"));
        assert_eq!(groups.len(), 1, "{moved:?}");
        (agent, ())
    })
    .await;
}

#[tokio::test]
async fn slow_a_batch_at_10_a_tick_reaches_the_server_10_moves_at_a_time_over_ticks() {
    on_paper(world().await, ONCE_STEPS, |world, paper| async move {
        let (agent, seen) = full_inventory_into_the_sell_screen(&world, &paper, ", 10").await;
        let moved = moves(&seen);

        let arrivals: Vec<i64> = moved
            .iter()
            .filter_map(|click| click.number("arrived"))
            .collect();
        let mut waits: Vec<i64> = arrivals
            .windows(2)
            .map(|pair| (pair[1] - pair[0]) / 1_000)
            .collect();
        waits.sort_unstable_by_key(|wait| core::cmp::Reverse(*wait));
        waits.truncate(5);
        eprintln!(
            "PACED server ticks {:?}; the longest waits between two moves, in µs: {waits:?}",
            runs(&moved, "tick")
        );
        assert_eq!(at_10_a_tick(&arrivals), Ok(()), "{arrivals:?}");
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
        world().await,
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
            // A batch is one group of 36; the last may still be on its way
            // into the log.
            let (batches, gaps) = groups(&moved);
            let sizes: Vec<usize> = batches.iter().map(Vec::len).collect();
            let (_, whole) = sizes.split_last().expect("batches");
            assert!(whole.iter().all(|size| *size == 36), "{sizes:?}");
            // Each batch moved every stack: the next goes the other way.
            let into: Vec<bool> = batches
                .iter()
                .map(|batch| raws(batch).iter().all(|raw| *raw >= 54))
                .collect();
            assert!(into.windows(2).all(|pair| pair[0] != pair[1]), "{into:?}");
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
            let mut gaps = gaps;
            gaps.sort_unstable();
            eprintln!(
                "BACK AND FORTH {} batches, {} moves in {} ms: {} moves a second and {} batches a minute; at most {most} moves in {LIMITER_WINDOW:?}; ms between batches' arrivals: min {:?} median {:?} max {:?}",
                batches.len(),
                moved.len(),
                span / 1_000_000,
                a_second(moved.len()),
                a_second(batches.len() * 60),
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

// --- How a paced batch is told from another, on arrivals of the test's own ---

/// Arrivals of groups of `sizes` moves, `apart` ms after one another, the
/// moves of one 50 µs apart: what the bot sends, as it leaves.
fn sent(sizes: &[i64], apart: i64) -> Vec<i64> {
    sizes
        .iter()
        .zip(0..)
        .flat_map(|(size, group)| (0..*size).map(move |n| group * apart * 1_000_000 + n * 50_000))
        .collect()
}

/// `arrivals` with everything that would come in the 50 ms after `from` ms
/// held up until they're over, then 20 µs apart.
fn stalled(arrivals: Vec<i64>, from: i64) -> Vec<i64> {
    let from = from * 1_000_000;
    let mut ready = from + 50_000_000;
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

#[rstest::rstest]
#[case::as_it_left(sent(&[10, 10, 10, 6], 50))]
#[case::ticks_that_lag(sent(&[10, 10, 10, 6], 400))]
#[case::the_first_group_held_up(stalled(sent(&[10, 10, 10, 6], 50), -2))]
#[case::the_second_held_up(stalled(sent(&[10, 10, 10, 6], 50), 48))]
#[case::the_third_held_up(stalled(sent(&[10, 10, 10, 6], 50), 98))]
#[case::the_last_held_up(stalled(sent(&[10, 10, 10, 6], 50), 148))]
fn a_batch_at_10_a_tick_is_known_though_a_stall_of_50_ms_holds_a_group_up(
    #[case] arrivals: Vec<i64>,
) {
    assert_eq!(at_10_a_tick(&arrivals), Ok(()), "{arrivals:?}");
}

#[rstest::rstest]
#[case::all_at_once(sent(&[36], 0), "36 moves in groups from")]
#[case::all_at_once_behind_a_stall(stalled(sent(&[36], 0), 0), "36 moves in groups from")]
#[case::groups_of_another_size(sent(&[12, 12, 12], 50), "36 moves in groups from")]
#[case::a_move_a_tick(sent(&[1; 36], 50), "36 moves in groups from")]
#[case::a_group_too_few(sent(&[10, 10, 10], 50), "30 moves in groups from")]
#[case::groups_with_no_tick_between_them(
    sent(&[10, 10, 10, 6], 5),
    "the fourth group 15 ms after the first"
)]
fn a_batch_sent_otherwise_isnt_one_at_10_a_tick(#[case] arrivals: Vec<i64>, #[case] why: &str) {
    let refused = at_10_a_tick(&arrivals).unwrap_err();

    assert!(refused.starts_with(why), "{refused}");
}
