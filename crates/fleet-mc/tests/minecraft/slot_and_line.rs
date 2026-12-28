//! A chat line or a command right behind a hotbar selection (Plan.md P18.36;
//! ADR-0065's amendment of 2026-12-27): with which item in its hand does the
//! server run it?
//!
//! Two different items lie in two hotbar slots. The bot holds the other one,
//! selects the wanted one and sends a command that takes what's in the hand:
//! `/ah sell <price>` on Paper, where the harness lists at once (`harness
//! confirm off`), and `/data modify … from entity @s SelectedItem.id` on
//! vanilla, which only an operator may run. A vanilla server has no command
//! for everyone that reads the hand.
//!
//! **The two servers take a command and a packet from two queues,** the
//! command as a task of the server's, the slot's name as a packet, so the
//! order they were sent in says nothing. The `MEASURE` lines say how many of
//! each order's tries met which item. Each order runs on a server with
//! nothing to do and on one that lags.

use core::time::Duration;
use std::collections::BTreeMap;
use std::time::Instant;

use fleet_core::chat::ChatMessage;
use fleet_core::mc::{SessionError, SessionHandle as _};
use fleet_core::mode::{GameAction, HotbarSlot};
use tokio::time::timeout;

use crate::checks::ticks_pass;
use crate::harness::{Mode, Server, WITHIN, within};
use crate::live::{at, replace, selects, the_servers_held, until};
use crate::screens::{Bench, FEET, NAME, lock};

/// The slots the two items lie in, and what they are.
const WANTED: u8 = 2;
const OTHER: u8 = 5;
const WANTED_ITEM: &str = "minecraft:diamond";
const OTHER_ITEM: &str = "minecraft:cobblestone";
/// How often each order is tried.
const TRIES: usize = 20;
/// The first slot of the hotbar in window 0.
const HOTBAR: u16 = 36;
/// The chest east of the bot, on vanilla.
const CHEST: (i32, i32, i32) = (2, FEET, 0);
/// How long a click on the chest may take to open it, at four ticks a second
/// too.
const A_CLICKS_SCREEN: Duration = Duration::from_secs(5);
const CLICKS_AT_MOST: usize = 3;

/// The orders a script's calls can have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Order {
    /// `hotbar.select(wanted); chat.send(…)`.
    SelectLine,
    /// `menu.close(); hotbar.select(wanted); chat.send(…)`.
    CloseSelectLine,
    /// `menu.close(); chat.send(…); hotbar.select(other)`: the line waits
    /// for the close's reply, and is meant for the slot before.
    CloseLineSelect,
    /// `chat.send(…); hotbar.select(other)`: the line has nothing to wait
    /// for and goes out at once.
    LineSelect,
}

/// Which slot a line is meant for, as a script's is: the one it saw, or
/// selected right before.
fn meant(slot: u8) -> HotbarSlot {
    HotbarSlot::try_from(slot).unwrap()
}

/// Which of the servers it is: the command that takes what's in the hand,
/// and where its record is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Vanilla,
    Paper,
}

impl Kind {
    fn line(self, number: usize) -> String {
        match self {
            Self::Paper => format!("/ah sell {number}"),
            Self::Vanilla => format!(
                "/data modify storage afkfleet:hand met.t{number} set from entity @s SelectedItem.id"
            ),
        }
    }

    /// What each line met so far, by its number.
    async fn met(self, bench: &Bench) -> BTreeMap<usize, String> {
        match self {
            Self::Paper => (bench.server.log().await.lines())
                .filter_map(|line| {
                    let (_, record) = line.split_once("harness-listed ")?;
                    let field = |name: &str| {
                        (record.split(' '))
                            .find_map(|field| field.strip_prefix(name)?.strip_prefix('='))
                    };
                    // "7" or "7.00": the harness keeps the price as it was typed.
                    let price = field("price")?.split('.').next()?.parse().ok()?;
                    Some((price, field("item")?.to_owned()))
                })
                .collect(),
            Self::Vanilla => (bench.rcon("data get storage afkfleet:hand met").await)
                .split_once('{')
                .map_or("", |(_, met)| met)
                .trim_end_matches('}')
                .split(", ")
                .filter_map(|entry| {
                    let (number, item) = entry.split_once(": ")?;
                    let number = number.trim_matches('"').strip_prefix('t')?;
                    Some((number.parse().ok()?, item.trim_matches('"').to_owned()))
                })
                .collect(),
        }
    }

    /// Forgets vanilla's records: RCON cuts an answer off that got too long.
    async fn starts_anew(self, bench: &Bench) {
        if self == Self::Vanilla {
            bench.rcon("data remove storage afkfleet:hand met").await;
        }
    }

    async fn opens_a_screen(self, bench: &Bench) {
        match self {
            Self::Paper => {
                bench.rcon(&format!("harness open {NAME} ah")).await;
                bench.screen("Auction House").await;
            }
            Self::Vanilla => {
                let (x, y, z) = CHEST;
                let (x, y, z) = (f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5);
                for _ in 0..CLICKS_AT_MOST {
                    let before = lock(&bench.wire).talk.len();
                    let sent_before = bench.sent_so_far();
                    bench.use_at(x, y, z).await;
                    if timeout(A_CLICKS_SCREEN, bench.screen("Chest"))
                        .await
                        .is_ok()
                    {
                        return;
                    }
                    // Once in some 2,000 clicks no screen came, and it isn't
                    // known why. A click that went out and opened nothing is
                    // made again, as a player would. One that never went out,
                    // or a screen that came and that the bot doesn't show, is
                    // the bot's fault.
                    let talk: Vec<_> = (lock(&bench.wire).talk.iter().skip(before))
                        .map(|(tick, line)| format!("{tick} {line}"))
                        .collect();
                    let near = bench
                        .rcon(&format!(
                            "execute at {NAME} as @e[distance=..6] run data get entity @s Pos"
                        ))
                        .await;
                    let sent = bench.last_sent(12);
                    eprintln!("NO SCREEN: {talk:#?}\nsent last: {sent:#?}\nnear: {near}");
                    assert!(
                        bench.used_since(sent_before, CHEST),
                        "the bot never used the chest: its click was lost before the wire"
                    );
                    assert!(
                        !talk.iter().any(|line| line.contains("opens")),
                        "the server opened a screen, and the bot has none: {talk:#?}"
                    );
                }
                panic!("no chest opened after {CLICKS_AT_MOST} clicks");
            }
        }
    }
}

fn select(slot: u8) -> GameAction {
    GameAction::SelectHotbarSlot { slot: meant(slot) }
}

fn message(text: &str) -> ChatMessage {
    ChatMessage::try_from(text).unwrap()
}

/// The two items are where they belong, and the bot holds `held`.
async fn is_ready(bench: &Bench, held: u8) {
    let missing = |known: &_, slot: u8, item: &str| {
        at(known, HOTBAR + u16::from(slot)).as_deref() != Some(&format!("1 {item}"))
    };
    let known = until(bench, "the hotbar", |_| true).await;
    for (slot, item) in [(WANTED, WANTED_ITEM), (OTHER, OTHER_ITEM)] {
        if missing(&known, slot, item) {
            replace(bench, &format!("hotbar.{slot}"), &format!("{item} 1")).await;
        }
    }
    until(bench, "the two items", |known| {
        !missing(known, WANTED, WANTED_ITEM) && !missing(known, OTHER, OTHER_ITEM)
    })
    .await;
    selects(bench, held).await;
    let deadline = Instant::now() + WITHIN;
    while the_servers_held(bench).await != held {
        assert!(Instant::now() < deadline, "the server has another slot");
    }
}

/// Tries `order` [`TRIES`] times, the lines numbered from `first`. Returns
/// how many of them met each item, and the lines the session didn't send.
async fn tries(
    bench: &Bench,
    kind: Kind,
    order: Order,
    first: usize,
) -> (BTreeMap<String, usize>, usize) {
    let mut met = BTreeMap::new();
    let mut unsent = 0;
    kind.starts_anew(bench).await;
    for number in first..first + TRIES {
        let held = match order {
            Order::CloseLineSelect | Order::LineSelect => WANTED,
            Order::SelectLine | Order::CloseSelectLine => OTHER,
        };
        is_ready(bench, held).await;
        if matches!(order, Order::CloseSelectLine | Order::CloseLineSelect) {
            kind.opens_a_screen(bench).await;
            bench.close().await;
        }
        let line = (bench.session).send_chat(message(&kind.line(number)), Some(meant(WANTED)));
        let sent = match order {
            Order::CloseLineSelect | Order::LineSelect => {
                let (sent, ()) = within("a line and a selection", async {
                    tokio::join!(biased; line, bench.perform(select(OTHER)))
                })
                .await;
                sent
            }
            Order::SelectLine | Order::CloseSelectLine => {
                bench.perform(select(WANTED)).await;
                within("a line", line).await
            }
        };
        if sent.is_err() {
            assert_eq!(sent, Err(SessionError::SlotUnconfirmed));
            unsent += 1;
            continue;
        }
        let item = within("the line's record", async {
            loop {
                if let Some(item) = kind.met(bench).await.remove(&number) {
                    return item;
                }
                ticks_pass(&bench.session, 1).await;
            }
        })
        .await;
        if kind == Kind::Paper {
            // The bot sees it gone too, or the next try would believe it's there.
            let slot = if item == WANTED_ITEM { WANTED } else { OTHER };
            until(bench, "the listed item gone", |known| {
                at(known, HOTBAR + u16::from(slot)).as_deref() == Some("")
            })
            .await;
        }
        *met.entry(item).or_insert(0) += 1;
    }
    (met, unsent)
}

/// `chat.send(…); hotbar.select(other); chat.send(…)`: each line is run with the
/// slot it's meant for. What went wrong, one line each try.
async fn a_line_on_each_side_of_a_selection(
    bench: &Bench,
    kind: Kind,
    first: &mut usize,
) -> Vec<String> {
    let mut wrong = Vec::new();
    kind.starts_anew(bench).await;
    for _ in 0..TRIES / 2 {
        let [one, two] = [*first, *first + 1];
        *first += 2;
        is_ready(bench, WANTED).await;
        let send = |number, slot| {
            (bench.session).send_chat(message(&kind.line(number)), Some(meant(slot)))
        };
        let (before, (), after) = within("two lines and a selection", async {
            tokio::join!(biased; send(one, WANTED), bench.perform(select(OTHER)), send(two, OTHER))
        })
        .await;
        assert_eq!([before, after], [Ok(()); 2]);
        let met = within("both lines' records", async {
            loop {
                let mut met = kind.met(bench).await;
                if let (Some(one), Some(two)) = (met.remove(&one), met.remove(&two)) {
                    return [one, two];
                }
                ticks_pass(&bench.session, 1).await;
            }
        })
        .await;
        if met != [WANTED_ITEM, OTHER_ITEM] {
            wrong.push(format!("{}: {met:?}", bench.name));
        }
        if kind == Kind::Paper {
            until(bench, "both items gone", |known| {
                [WANTED, OTHER]
                    .iter()
                    .all(|slot| at(known, HOTBAR + u16::from(*slot)).as_deref() == Some(""))
            })
            .await;
        }
    }
    eprintln!(
        "MEASURE {}: a line on each side of a selection: {} of {} wrong",
        bench.name,
        wrong.len(),
        TRIES / 2
    );
    wrong
}

/// Every order on this server as it is now, `load` naming it: what went
/// wrong, one line each.
async fn every_order(bench: &Bench, kind: Kind, load: &str, first: &mut usize) -> Vec<String> {
    let mut wrong = Vec::new();
    for order in [
        Order::SelectLine,
        Order::CloseSelectLine,
        Order::CloseLineSelect,
        Order::LineSelect,
    ] {
        let (met, unsent) = tries(bench, kind, order, *first).await;
        *first += TRIES;
        let line = format!(
            "{} {load}: {order:?}: met {met:?}, not sent {unsent}",
            bench.name
        );
        eprintln!("MEASURE {line}");
        if met != BTreeMap::from([(WANTED_ITEM.to_owned(), TRIES)]) {
            wrong.push(line);
        }
    }
    wrong
}

/// The numbers of the lines that met an item, up to now.
async fn records(bench: &Bench, kind: Kind) -> Vec<usize> {
    kind.met(bench).await.into_keys().collect()
}

/// Line `number` was run, with `item` in the hand.
async fn is_recorded(bench: &Bench, kind: Kind, number: usize, item: &str) {
    within("a line's record", async {
        loop {
            if let Some(met) = kind.met(bench).await.remove(&number) {
                assert_eq!(met, item, "line {number}");
                return;
            }
            ticks_pass(&bench.session, 1).await;
        }
    })
    .await;
}

/// What becomes of a selection of `slot` and the line `text` behind it, on a
/// server that stands still meanwhile.
async fn while_it_stands_still(bench: &Bench, slot: u8, text: &str) -> Result<(), SessionError> {
    bench.freeze().await;
    let answer = within("a selection and a line", async {
        // The selection itself waits a moment at most, for the last line.
        let selected = bench.session.perform(select(slot)).await;
        assert_eq!(selected, Ok(()));
        (bench.session.send_chat(message(text), Some(meant(slot)))).await
    })
    .await;
    bench.thaw();
    answer
}

/// The line `text`, meant for `slot`, once a server that stood still has caught
/// up.
async fn once_it_caught_up(bench: &Bench, slot: u8, text: &str) {
    let sent = within("the next line", async {
        loop {
            let line = message(text);
            let sent = bench.session.send_chat(line, Some(meant(slot))).await;
            if sent != Err(SessionError::SlotUnconfirmed) {
                return sent;
            }
        }
    })
    .await;
    assert_eq!(sent, Ok(()));
}

/// The user's rule of 2026-12-28: with nothing in the slot the server has nor
/// in the one the bot selected, no wrong item can be used. So a line goes out
/// after its wait, though the server stands still, and is run once it goes on.
///
/// **Not behind a line the server may still have to run,** which may fill the
/// slots, as `/kit` does. The bot hears that a line was read only where it
/// asked behind it: so line `line` holds the next one back, and the one after
/// that, with a selection behind it on a server that answers, doesn't.
async fn with_nothing_in_the_hands(bench: &Bench, line: usize) {
    const EMPTY: [u8; 2] = [7, 8];
    let [held, wanted] = EMPTY;
    until(bench, "two empty slots", |known| {
        EMPTY
            .iter()
            .all(|slot| at(known, HOTBAR + u16::from(*slot)).as_deref() == Some(""))
    })
    .await;
    selects(bench, held).await;
    let runs = |line| format!("/data modify storage afkfleet:hand met.t{line} set value \"ran\"");
    let [unread, held_back, read, sent] = [line, line + 1, line + 2, line + 3];

    // Behind this one the server has said that it has the slot, and nothing of
    // the line itself.
    let answer = within(
        "a line",
        (bench.session).send_chat(message(&runs(unread)), Some(meant(held))),
    )
    .await;
    assert_eq!(answer, Ok(()));
    let answer = while_it_stands_still(bench, wanted, &runs(held_back)).await;
    assert_eq!(answer, Err(SessionError::SlotUnconfirmed));

    // The selection behind this one asks whether the server has read it.
    once_it_caught_up(bench, wanted, &runs(read)).await;
    selects(bench, held).await;
    let answer = while_it_stands_still(bench, wanted, &runs(sent)).await;
    assert_eq!(answer, Ok(()));
    is_recorded(bench, Kind::Vanilla, sent, "ran").await;
    let met = Kind::Vanilla.met(bench).await;
    assert!(!met.contains_key(&held_back), "{met:?}");
}

/// A server that stands still says nothing, so nobody knows which slot a line
/// would meet: it isn't sent, not then and not once the server goes on. The
/// next one is.
async fn a_server_that_stands_still(bench: &Bench, kind: Kind, first: usize) {
    is_ready(bench, OTHER).await;
    let answer = while_it_stands_still(bench, WANTED, &kind.line(first)).await;
    assert_eq!(answer, Err(SessionError::SlotUnconfirmed));

    // A line that was sent would have been run by the time a later one is.
    let next = first + 1;
    once_it_caught_up(bench, WANTED, &kind.line(next)).await;
    within("the next line's record", async {
        while !records(bench, kind).await.contains(&next) {
            ticks_pass(&bench.session, 1).await;
        }
    })
    .await;
    let met = kind.met(bench).await;
    assert_eq!(met.get(&next).map(String::as_str), Some(WANTED_ITEM));
    assert!(!met.contains_key(&first), "{met:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_a_line_behind_a_selection_the_server_doesnt_take_isnt_sent() {
    let vanilla = Bench::new(Server::start(Mode::Offline).await, "vanilla").await;
    vanilla.rcon(&format!("op {NAME}")).await;
    a_server_that_stands_still(&vanilla, Kind::Vanilla, 1).await;
    with_nothing_in_the_hands(&vanilla, 3).await;
    within("disconnect", vanilla.session.disconnect()).await;
    drop(vanilla);

    let paper = Bench::new(Server::start_paper().await, "paper").await;
    paper.rcon("harness reset").await;
    paper.rcon("harness confirm off").await;
    a_server_that_stands_still(&paper, Kind::Paper, 1).await;

    // A plugin that refuses the slot: the server names the old one again.
    is_ready(&paper, OTHER).await;
    paper.rcon("harness holds cancel").await;
    paper.perform(select(WANTED)).await;
    let refused = within(
        "a line",
        paper
            .session
            .send_chat(message(&Kind::Paper.line(11)), Some(meant(WANTED))),
    )
    .await;
    // A line that's meant for no slot, as one a user types, goes out with the
    // one the server kept.
    paper.perform(select(WANTED)).await;
    let typed = within(
        "a user's line",
        (paper.session).send_chat(message(&Kind::Paper.line(13)), None),
    )
    .await;
    assert_eq!(refused, Err(SessionError::AnotherSlot));
    assert_eq!(typed, Ok(()));
    is_recorded(&paper, Kind::Paper, 13, OTHER_ITEM).await;
    paper.rcon("harness holds allow").await;
    assert_eq!(the_servers_held(&paper).await, OTHER);
    is_ready(&paper, OTHER).await;

    // Selected again, it's taken.
    paper.perform(select(WANTED)).await;
    let taken = within(
        "a line",
        paper
            .session
            .send_chat(message(&Kind::Paper.line(12)), Some(meant(WANTED))),
    )
    .await;
    assert_eq!(taken, Ok(()));
    is_recorded(&paper, Kind::Paper, 12, WANTED_ITEM).await;
    assert!(!records(&paper, Kind::Paper).await.contains(&11));
    within("disconnect", paper.session.disconnect()).await;
}

/// Paper takes no slot's name from a sleeping player, and says nothing of it: a
/// line that's meant for that slot isn't sent, and out of the bed it is.
#[tokio::test(flavor = "multi_thread")]
async fn slow_a_line_behind_a_slot_selected_in_a_bed_on_paper() {
    let bench = Bench::new(Server::start_paper().await, "paper").await;
    bench.rcon("harness reset").await;
    bench.rcon("harness confirm off").await;
    let (x, y, z) = CHEST;
    let pillow = x + 1;
    for command in [
        format!("setblock {x} {y} {z} minecraft:red_bed[facing=east,part=foot]"),
        format!("setblock {pillow} {y} {z} minecraft:red_bed[facing=east,part=head]"),
        "time set midnight".to_owned(),
        // The night goes on, though everyone sleeps.
        "gamerule minecraft:players_sleeping_percentage 101".to_owned(),
    ] {
        let answer = bench.rcon(&command).await;
        eprintln!("RCON {command}: {answer}");
    }
    is_ready(&bench, OTHER).await;
    let sleeps = async || {
        let timer = format!("data get entity {NAME} SleepTimer");
        !bench.rcon(&timer).await.trim().ends_with(" 0s")
    };

    let (x, y, z) = (f64::from(x) + 0.5, f64::from(y) + 0.3, f64::from(z) + 0.5);
    bench.use_at(x, y, z).await;
    within("the bot asleep", async {
        while !sleeps().await {
            ticks_pass(&bench.session, 1).await;
        }
    })
    .await;
    // The bot hears of its bed at the end of the server's tick.
    ticks_pass(&bench.session, 5).await;
    bench.perform(select(WANTED)).await;
    let line = message(&Kind::Paper.line(1));
    let asleep = within("a line", bench.session.send_chat(line, Some(meant(WANTED)))).await;
    let held = the_servers_held(&bench).await;
    let slept_on = sleeps().await;
    // Whatever hurts a sleeping player wakes it up.
    bench.rcon(&format!("damage {NAME} 1")).await;
    within("the bot awake", async {
        while sleeps().await {
            ticks_pass(&bench.session, 1).await;
        }
    })
    .await;
    let line = message(&Kind::Paper.line(2));
    let awake = within("a line", bench.session.send_chat(line, Some(meant(WANTED)))).await;

    assert!(slept_on, "it slept through the first line");
    assert_eq!(held, OTHER, "Paper took no slot from the sleeping bot");
    assert_eq!(asleep, Err(SessionError::SlotUnconfirmed));
    assert_eq!(awake, Ok(()));
    is_recorded(&bench, Kind::Paper, 2, WANTED_ITEM).await;
    assert!(!records(&bench, Kind::Paper).await.contains(&1));
    within("disconnect", bench.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_a_line_behind_a_selection_on_paper() {
    let bench = Bench::new(Server::start_paper().await, "paper").await;
    bench.rcon("harness reset").await;
    bench.rcon("harness confirm off").await;
    // An operator isn't kicked for so many commands in a row.
    bench.rcon(&format!("op {NAME}")).await;
    let mut first = 1;

    let mut wrong = every_order(&bench, Kind::Paper, "idle", &mut first).await;
    wrong.extend(a_line_on_each_side_of_a_selection(&bench, Kind::Paper, &mut first).await);
    // Nearly a whole tick: what comes in meanwhile is taken together, in the
    // wait for the next one.
    bench.rcon("harness busy 45").await;
    wrong.extend(every_order(&bench, Kind::Paper, "busy", &mut first).await);
    // Longer than a tick may take: the server never waits for its next one.
    bench.rcon("harness busy 60").await;
    wrong.extend(every_order(&bench, Kind::Paper, "lagging", &mut first).await);

    assert_eq!(wrong, Vec::<String>::new());
    within("disconnect", bench.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_a_line_behind_a_selection_on_vanilla() {
    let bench = Bench::new(Server::start(Mode::Offline).await, "vanilla").await;
    bench.rcon(&format!("op {NAME}")).await;
    let (x, y, z) = CHEST;
    bench
        .rcon(&format!("setblock {x} {y} {z} minecraft:chest"))
        .await;
    let mut first = 1;

    let mut wrong = every_order(&bench, Kind::Vanilla, "idle", &mut first).await;
    wrong.extend(a_line_on_each_side_of_a_selection(&bench, Kind::Vanilla, &mut first).await);
    // Four ticks a second: a packet waits for the next, a command doesn't.
    bench.rcon("tick rate 4").await;
    wrong.extend(every_order(&bench, Kind::Vanilla, "slowed", &mut first).await);

    assert_eq!(wrong, Vec::<String>::new());
    within("disconnect", bench.session.disconnect()).await;
}
