//! A screen that opens while the bot's own close is unanswered (Plan.md
//! P17.19; ADR-0036, R1): the long run's part 5 stall, made on purpose.
//!
//! The script clicks in the auction house every second. While the server
//! is frozen (`docker pause`), a click's fate comes back `unanswered`, and
//! the script closes the screen and asks for the auction house again in
//! the same hook: the click, the close and `/ah` all wait in the socket,
//! and the server is thawed only once the bot has sent that chat. Paper
//! 26.4.1 runs a chat command between ticks and the screen packets at a
//! tick's start, so at the thaw it may run `/ah` first: its opening closes
//! the old screen, and the bot's close, which names the old window, closes
//! the new one, as a server's close handler closes whatever is open. Which
//! comes first is the threads' race at the thaw, so the case freezes again
//! until it has seen that order, the harness's `reason=OPEN_NEW` close.
//!
//! After each thaw, what the bot holds open, as its script says it, must
//! be what `harness state` says the server has open, and the script must
//! click in a screen opened after the thaw. Before P17.19 the bot took the new screen as open where
//! the server had none, and its clicks went nowhere for good.

use core::time::Duration;
use std::rc::Rc;
use std::time::Instant;

use fleet_core::script::{LeashRadius, MessageDraft, ScriptDraft, ToolGuard};

use crate::harness::agent::Agent;
use crate::harness::paper::{Paper, Record, of_kind, unasked};
use crate::harness::world::World;
use crate::slow_scripts::{entries, logged, request};

use super::{
    NAME, agent, but_the_joins_answers, fits, harness, on_paper, online_state, scripted_bot, world,
};

const STEPS: Duration = Duration::from_secs(300);
const _: () = assert!(fits(STEPS));
/// The most freezes the case makes to see `/ah` run before the close.
const ATTEMPTS: usize = 12;
/// How many times it must see it.
const RACES: usize = 2;
/// How long an attempt's thaw may take to settle: the script asks again
/// for a screen every 3 s, and its next click comes a second after one
/// opens.
const SETTLE: Duration = Duration::from_secs(30);
/// How long the server stays frozen at most: below Paper's 15 s keep-alive
/// check.
const FREEZE: Duration = Duration::from_secs(12);
/// How often a wait asks the server and the bot at most.
const READ_EVERY: Duration = Duration::from_millis(250);
/// The auction house's title.
const HOUSE: &str = "Auction House";
/// The agent's line for every chat the bot's mode sent.
const SENT_CHAT: &str = "the bot's mode sent chat";
/// What the script says of the screen it holds open.
const HOLDS: &str = "Holds ";
/// How many of the script's clicks a screen opened after a thaw must take:
/// the next freeze comes some seconds on, within the script's lines.
const CLICKS: usize = 3;

/// It asks for the auction house until one opens, and clicks its empty
/// first slot every second. A click without an answer closes the screen
/// and asks again in the same hook. Whenever the screen it holds open
/// changes, it says which, a game tick or so later: `Holds Auction House.`
/// or `Holds none.` (a script writes 20 lines a minute at most).
const CLOSING: &str = r#"fn on_join(first) {
    if first {
        state.held = "";
        timer.after(1000, "open");
        timer.every(250, "look");
    }
}

fn on_timer(name) {
    if name == "open" {
        if !menu.open {
            chat.send("auction");
            timer.after(3000, "open");
        }
    } else if name == "click" {
        if menu.open && !menu.pending {
            menu.click(0);
        }
    } else if name == "look" {
        let now = if menu.open { menu.title } else { "none" };
        if now != state.held {
            state.held = now;
            log.info(`Holds ${now}.`);
        }
    }
}

fn on_menu_open() {
    timer.every(1000, "click");
}

fn on_click(result) {
    if result.reason == "unanswered" {
        menu.close();
        chat.send("auction");
        timer.after(3000, "open");
    }
}
"#;

/// The mode: its script, `/ah` declared.
fn closing() -> fleet_api_types::script::ModeScriptRequest {
    request(ScriptDraft {
        api: 2,
        source: CLOSING.to_owned(),
        leash: LeashRadius::DEFAULT.blocks(),
        tool_guard: ToolGuard::DEFAULT.uses_left(),
        block_guard: Vec::new(),
        messages: vec![MessageDraft {
            key: "auction".to_owned(),
            text: "/ah".to_owned(),
            values: Vec::new(),
        }],
        patterns: Vec::new(),
        signs: Vec::new(),
    })
}

/// How many clicks came back `unanswered` so far.
fn unanswered(world: &World) -> usize {
    entries(world, "Menu", "Unanswered")
}

/// The title of the screen the bot holds open, or `none`, as its script
/// last said it: the bot's own view, which its hooks see. Empty before the
/// first.
fn bots_screen(world: &World) -> String {
    logged(world)
        .iter()
        .rev()
        .find_map(|logged| {
            let (_, held) = logged.entry.split_once(HOLDS)?;
            held.split_once('.').map(|(title, _)| title.to_owned())
        })
        .unwrap_or_default()
}

/// What one freeze and its thaw came to.
#[derive(Debug)]
struct Thaw {
    /// Whether `/ah` ran before the bot's close: the harness closed the old
    /// screen for the new one.
    raced: bool,
    /// The harness's opens and closes of the bot's screens from the freeze
    /// on, in order: `close OPEN_NEW`, `open`, `close PLAYER`.
    order: Vec<String>,
}

#[tokio::test]
async fn slow_a_screen_that_opens_before_the_reply_to_the_bots_close_is_closed_too() {
    on_paper(world().await, STEPS, races_at_the_thaw).await;
}

async fn races_at_the_thaw(world: Rc<World>, paper: Rc<Paper>) -> (Agent, ()) {
    let agent = agent(&world).await;
    let mode = world.owner.scripted_mode("closing", closing()).await.id;
    scripted_bot(&world, &paper, &agent, mode, 1).await;
    settled(&world, &paper, 0, "the first auction house").await;

    let mut thaws = Vec::new();
    while thaws.iter().filter(|thaw: &&Thaw| thaw.raced).count() < RACES {
        assert!(
            thaws.len() < ATTEMPTS,
            "`/ah` never ran before the close in {ATTEMPTS} thaws: {thaws:#?}"
        );
        thaws.push(freeze_and_thaw(&world, &paper).await);
    }

    for (n, thaw) in thaws.iter().enumerate() {
        eprintln!("CLOSING thaw {}: {}", n + 1, thaw.order.join(", "));
    }
    let raced = thaws.iter().filter(|thaw| thaw.raced).count();
    eprintln!(
        "CLOSING {raced} of {} thaws ran /ah before the close",
        thaws.len()
    );
    let log = paper.log(Duration::from_secs(20)).await.unwrap();
    assert_eq!(
        unasked(&but_the_joins_answers(&log), &[NAME], &[]),
        Vec::<String>::new()
    );
    (agent, ())
}

/// Freezes the server until a click's fate came back `unanswered` and the
/// bot sent `/ah` behind its close, thaws it, and waits until the bot and
/// the server agree on an auction house opened after the thaw, and the
/// script clicked in it.
async fn freeze_and_thaw(world: &World, paper: &Paper) -> Thaw {
    let from = harness(paper).await.len();
    let (fates, chats) = (unanswered(world), world.logs.count(SENT_CHAT));
    paper.frozen(true).await.unwrap();
    let sent = world
        .logs
        .within(FREEZE, async || {
            unanswered(world) > fates && world.logs.count(SENT_CHAT) > chats
        })
        .await;
    paper.frozen(false).await.unwrap();
    assert!(sent, "no click unanswered and `/ah` sent within {FREEZE:?}");
    let records = settled(world, paper, from, "the thaw").await;
    let raced = of_kind(&records, "close", NAME)
        .iter()
        .any(|close| close.get("reason") == Some("OPEN_NEW"));
    let order = records
        .iter()
        .filter(|record| record.of(NAME) && (record.kind == "open" || record.kind == "close"))
        .map(|record| match record.get("reason") {
            Some(reason) => format!("{} {reason}", record.kind),
            None => record.kind.clone(),
        })
        .collect();
    Thaw { raced, order }
}

/// Waits until an auction house the harness opened for the bot after its
/// `from`th record is open on both sides, and the script clicked in it
/// [`CLICKS`] times. Returns the records from `from` on; fails naming what
/// each side holds.
async fn settled(world: &World, paper: &Paper, from: usize, what: &str) -> Vec<Record> {
    let mut last: Option<Instant> = None;
    let mut seen = (String::new(), String::new(), Vec::new());
    let came = world
        .logs
        .within(SETTLE, async || {
            if last.is_some_and(|at| at.elapsed() < READ_EVERY) {
                return false;
            }
            last = Some(Instant::now());
            let records: Vec<Record> = harness(paper).await.into_iter().skip(from).collect();
            let server = online_state(paper, NAME)
                .await
                .and_then(|state| state.get("screen").map(str::to_owned))
                .unwrap_or_default();
            let bots = bots_screen(world);
            let opened = records.iter().rposition(|record| {
                record.kind == "open" && record.of(NAME) && record.get("screen") == Some(HOUSE)
            });
            let clicked = opened.is_some_and(|at| {
                records
                    .iter()
                    .skip(at)
                    .filter(|record| {
                        record.kind == "click"
                            && record.of(NAME)
                            && record.get("screen") == Some(HOUSE)
                    })
                    .count()
                    >= CLICKS
            });
            let done = clicked && server == HOUSE && bots == HOUSE;
            seen = (bots, server, records);
            done
        })
        .await;
    let (bots, server, records) = seen;
    assert!(
        came,
        "{what}: not settled within {SETTLE:?}; the bot holds {bots:?} open, the server {server:?}; the harness's records since: {records:#?}"
    );
    records
}
