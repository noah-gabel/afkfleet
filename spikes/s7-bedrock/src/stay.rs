//! Plan.md P18.10, part 0: a stay of hours in a world where something goes on. The bot stands in a pen
//! among a farm's animals, with teams that come and go, sounds, and a floating text that changes. It
//! never moves. Every few minutes it opens the menu of four rows that keeps its items, puts its two
//! stacks in, takes them back and closes it.
//!
//! `stay:<minutes>/<every how many>`, inside the rig's containers (stay.sh, compose.stay.yaml). It
//! writes `stay.txt` a menu a line, and `events.txt` at its end.

use std::collections::BTreeMap;

use super::inside::{Console, note};
use super::*;

/// What came to the bot from the translator: how many packets, and the longest wait for one.
#[derive(Default)]
struct Came {
    packets: u64,
    last: Option<Instant>,
    /// The longest wait since the last menu, and of the whole stay with its time of day.
    lately: Duration,
    longest: (Duration, String),
}

#[derive(Resource, Clone, Default)]
pub struct Flow(Arc<Mutex<Came>>);

pub fn watches(app: &mut App, flow: &Flow) {
    app.insert_resource(flow.clone()).add_systems(Update, comes);
}

fn comes(flow: Res<Flow>, mut packets: MessageReader<ReceiveGamePacketEvent>) {
    let count = packets.read().count() as u64;
    if count == 0 {
        return;
    }
    let (mut came, now) = (flow.0.lock().unwrap(), Instant::now());
    came.packets += count;
    let waited = came.last.replace(now).map_or(Duration::ZERO, |last| now - last);
    came.lately = came.lately.max(waited);
    if waited > came.longest.0 {
        came.longest = (waited, chrono::Utc::now().format("%H:%M:%S").to_string());
    }
}

const ANIMALS: &[&str] = &[
    "sheep", "sheep", "sheep", "cow", "cow", "pig", "pig", "chicken", "chicken", "goat", "goat", "goat", "frog", "frog", "frog", "bee", "bee", "cat",
    "parrot", "parrot", "panda", "mooshroom", "axolotl", "villager", "villager", "iron_golem", "copper_golem", "allay", "armadillo", "horse",
    "donkey", "llama", "rabbit", "turtle", "camel", "sniffer",
];
/// So many are there at least: an axolotl doesn't live long on land.
const LEAST: usize = 30;

/// The pen: 17 blocks each way with a roof, so that nothing flies off, and the bot in a cell of fences
/// in its middle. In one corner a dispenser shears a sheep.
async fn pen(name: &str) {
    for command in [
        "fill -9 -60 -9 9 -55 9 minecraft:air",
        "fill -9 -60 -9 9 -55 -9 minecraft:barrier",
        "fill -9 -60 9 9 -55 9 minecraft:barrier",
        "fill -9 -60 -9 -9 -55 9 minecraft:barrier",
        "fill 9 -60 -9 9 -55 9 minecraft:barrier",
        "fill -9 -55 -9 9 -55 9 minecraft:barrier",
        "fill -1 -60 -1 1 -60 1 minecraft:oak_fence",
        "setblock 0 -60 0 minecraft:air",
        "setblock 6 -60 6 minecraft:dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:shears\",count:1,components:{\"minecraft:unbreakable\":{}}}]}",
        "summon minecraft:sheep 7.5 -60 6.5 {NoAI:1b,Invulnerable:1b,Tags:[\"shorn\"]}",
        "summon minecraft:text_display 2 -58 2 {text:\"rig\",Tags:[\"text\"]}",
    ] {
        let answer = rcon(command).await;
        println!("the pen: {command}: {answer}");
    }
    rcon(&format!("tp {name} 0.5 -60 0.5 0 0")).await;
    animals(ANIMALS.iter()).await;
}

async fn animals(kinds: impl Iterator<Item = &&'static str>) {
    for (n, kind) in kinds.enumerate() {
        let (x, z) = [(4, 4), (-4, 4), (4, -4), (-4, -4), (0, 5), (5, 0), (-5, 0), (0, -5)][n % 8];
        rcon(&format!("summon minecraft:{kind} {x} -60 {z} {{Tags:[\"farm\"]}}")).await;
    }
}

/// What goes on round the bot, until the run is over: about 1.5 rounds a second.
async fn goes_on(name: String, over: Arc<AtomicBool>, rounds: Arc<std::sync::atomic::AtomicU64>) {
    // A line of its own: the menus' answers don't wait behind it.
    let console = Console::new();
    let near = |command: &str| format!("execute at {name} run {command}");
    let mut sheared = 0;
    while !over.load(Relaxed) {
        let round = rounds.fetch_add(1, Relaxed) + 1;
        let team = format!("rig{}", round % 9);
        console.run(&format!("team add {team}")).await;
        console.run(&format!("team join {team} Player{}", round % 5)).await;
        console.run(&near("playsound rig:own.sound master @a ~ ~ ~")).await;
        console.run(&near("playsound minecraft:block.bell.use master @a ~ ~ ~")).await;
        console.run(&format!("data modify entity @e[type=minecraft:text_display,tag=text,limit=1] text set value \"rig {round}\"")).await;
        console.run(&format!("team remove {team}")).await;
        if round % 15 == 0 {
            // The wool is back at once, and what fell to the ground goes.
            console.run("data modify entity @e[type=minecraft:sheep,tag=shorn,limit=1] Sheared set value 0b").await;
            console.run("setblock 6 -59 6 minecraft:redstone_block").await;
            tokio::time::sleep(Duration::from_millis(400)).await;
            console.run("setblock 6 -59 6 minecraft:air").await;
            sheared += usize::from(console.run("data get entity @e[type=minecraft:sheep,tag=shorn,limit=1] Sheared").await.ends_with("1b"));
            console.run("kill @e[type=minecraft:item]").await;
        }
        if round % 200 == 0 {
            let there = console.run("execute if entity @e[tag=farm]").await;
            let count: usize = there.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            let new = LEAST.saturating_sub(count);
            animals(ANIMALS.iter().cycle().skip(round as usize % ANIMALS.len()).take(new)).await;
            note("world.txt", &format!("round {round}: {count} animals, {new} new ones; the sheep was shorn {sheared} times"));
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

/// The two stacks and the other item, as the server counts them.
const WITH_THE_BOT: &str = "own=128 menu=0 cursor=0 ground=0";
const IN_THE_MENU: &str = "own=0 menu=128 cursor=0 ground=0";
const OTHER: &str = "own=3 menu=0 cursor=0 ground=0";

impl Bot {
    /// Whether the bot sees in every slot what the server has there, within three seconds, and the
    /// server has the two stacks where they belong.
    async fn whole(&self, what: &str, wanted: &str, faults: &mut Vec<String>) {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let server = self.s7(&format!("slots {}", self.name)).await;
            let count = self.s7(&format!("count {} COBBLESTONE", self.name)).await;
            let bot = self.screen().await.as_ref().map(slots);
            if bot.as_deref() == Some(server.as_str()) && count == wanted {
                return;
            }
            if Instant::now() > deadline {
                faults.push(format!("{what}: the server counts {count} and has {server}; the bot sees {bot:?}"));
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// One menu: the stacks in with one `shift_click_all(slot, 1)`, back one by one, and the close.
    async fn one_menu(&self) -> (Vec<String>, String) {
        let (mut faults, asked) = (Vec::new(), Instant::now());
        self.chat("/menu sell4").await;
        let two = |screen: &Screen| Self::holding(screen, "minecraft:cobblestone").len() == 2;
        let (ready, screen) = self.screen_where(|screen| screen.title().as_str() == "Sell Items" && two(screen)).await;
        let Some(screen) = screen.filter(|_| ready) else {
            return (vec!["the menu didn't open with the two stacks in it".into()], String::new());
        };
        let opened = asked.elapsed();
        self.whole("opened", WITH_THE_BOT, &mut faults).await;
        let from = Self::holding(&screen, "minecraft:cobblestone")[0];
        let going = Instant::now();
        let into = match ShiftBatch::on(&screen, from, PerTick::try_from(1).ok()) {
            Ok(batch) => self.fate(MenuAction::ShiftBatch(Box::new(batch))).await,
            Err(refused) => format!("{refused:?}"),
        };
        let went = going.elapsed();
        self.whole("in", IN_THE_MENU, &mut faults).await;
        let coming = Instant::now();
        let mut back = Vec::new();
        for _ in 0..2 {
            let Some(screen) = self.screen().await else { break };
            let there = screen.own().take(27).find(|slot| slot.item().is_some_and(|item| item.id().as_str() == "minecraft:cobblestone")).map(Slot::index);
            let Some(click) = there.and_then(|slot| Click::on(&screen, ClickKind::Shift, slot).ok()) else { break };
            back.push(self.fate(MenuAction::Click(click)).await);
        }
        let came = coming.elapsed();
        self.whole("back", WITH_THE_BOT, &mut faults).await;
        if into != "ok" || back != ["ok", "ok"] {
            faults.push(format!("the clicks' fates: in {into}, back {back:?}"));
        }
        if let Some(screen) = self.screen().await {
            let _ = self.session.menu(MenuCommand::Close(screen.id())).await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        let state = self.server_state().await;
        if self.screen().await.is_some() || !state.contains("screen=none") || !state.contains("cursor=none") {
            faults.push(format!("the close: the bot has a menu={}, the server {state}", self.screen().await.is_some()));
        }
        for (item, wanted) in [("COBBLESTONE", WITH_THE_BOT), ("DIAMOND", OTHER)] {
            let count = self.s7(&format!("count {} {item}", self.name)).await;
            if count != wanted {
                faults.push(format!("after the close the server counts {count} of {item}"));
            }
        }
        (faults, format!("opened {opened:.0?}, in {went:.0?}, back {came:.0?}"))
    }

    pub async fn stay(&self, how: &str) {
        let mut numbers = how.split('/').filter_map(|n| n.parse::<u64>().ok());
        let (minutes, every) = (numbers.next().unwrap_or(10), numbers.next().unwrap_or(2));
        pen(&self.name).await;
        rcon(&format!("clear {}", self.name)).await;
        // Once and never again: what a menu loses stays lost.
        for (slot, what) in [(0, "cobblestone 64"), (1, "cobblestone 64"), (5, "diamond 3")] {
            rcon(&format!("item replace entity {} hotbar.{slot} with minecraft:{what}", self.name)).await;
        }
        let place = self.at().await;
        let (over, rounds) = (Arc::new(AtomicBool::new(false)), Arc::default());
        let goes_on = tokio::spawn(goes_on(self.name.clone(), Arc::clone(&over), Arc::clone(&rounds)));
        let (started, clock) = (Instant::now(), chrono::Utc::now());
        note("stay.txt", &format!("the stay begins: {minutes} minutes, a menu every {every}"));
        let (mut menus, mut whole) = (0, 0);
        for due in (0..=minutes / every).map(|n| n * every * 60) {
            // The first one not in the join's own dust.
            let due = started + Duration::from_secs(due.max(20));
            while Instant::now() < due && self.alive() {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            if !self.alive() {
                break;
            }
            let seen = self.session.observe().await.ok();
            let listed = rcon("list").await.contains(&self.name);
            let (faults, took) = self.one_menu().await;
            menus += 1;
            whole += usize::from(faults.is_empty());
            let (packets, lately) = {
                let mut came = self.flow.0.lock().unwrap();
                (came.packets, std::mem::take(&mut came.lately))
            };
            let bot = seen.as_ref().map(|seen| seen.facts.bot());
            note("stay.txt", &format!(
                "minute {} in the world={} on the server's list={listed} health={} moved={} menu={} ({took}) packets={packets} longest gap={lately:.0?} rounds={}{}",
                started.elapsed().as_secs() / 60, bot.is_some(), bot.map_or(0., |bot| bot.health),
                place.zip(bot).map_or("?".into(), |(from, bot)| format!("{:.2}", from.distance_to(bot.position))),
                if faults.is_empty() { "whole" } else { "NOT WHOLE" }, rounds.load(Relaxed),
                faults.iter().map(|fault| format!("\n    {fault}")).collect::<String>()
            ));
        }
        over.store(true, Relaxed);
        let stayed = started.elapsed();
        note("stay.txt", &format!(
            "the end: in the world={} for {:.0} of {} s ({} s by the clock on the wall); {whole} of {menus} menus whole; the longest gap between two packets {:?}",
            self.alive(), stayed.as_secs_f64(), minutes * 60, (chrono::Utc::now() - clock).num_seconds(), self.flow.0.lock().unwrap().longest
        ));
        let _ = goes_on.await;
        let mut kinds = BTreeMap::new();
        for (_, event) in self.events.lock().unwrap().iter() {
            let whole = format!("{event:?}");
            let name = whole.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default().to_owned();
            *kinds.entry(name).or_insert(0) += 1;
            if !matches!(event, SessionEvent::MenuUpdated(_) | SessionEvent::MenuOpened(_) | SessionEvent::MenuClosed(_) | SessionEvent::Clicked(_)) {
                note("events.txt", &whole);
            }
        }
        note("stay.txt", &format!("every event the bot got: {kinds:?}"));
        note("end", "over");
    }
}

/// Every slot that holds something, as the server's `s7 slots` writes them.
fn slots(screen: &Screen) -> String {
    let mut seen = format!("slots={}", screen.own().count() + screen.player().count());
    for slot in screen.own().chain(screen.player()) {
        if let Some(held) = slot.item() {
            let _ = write!(seen, " {}:{}*{}", slot.index(), held.id().as_str().trim_start_matches("minecraft:"), held.count());
        }
    }
    seen
}
