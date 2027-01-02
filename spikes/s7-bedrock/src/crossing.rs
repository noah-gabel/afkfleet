//! Plan.md P18.37: a proxy moves a Java bot from one server to the other while it sends a line, holds
//! a screen's click or close, or selects a hotbar slot. Is the line sent, on which server is it run,
//! and with which item?
//!
//! `cross:<key>=<value>,…`, on the rig with two servers behind Velocity or BungeeCord. The servers
//! give the bot different items in the same hotbar slots, and each saves it with a slot of its own
//! (`saved`), so what a line ran with says which slot and which server it was. The move is asked for
//! by the server's plugin, as a hub does, never by the bot: nothing of the bot's waits for it.
//!
//! - `when`: `now` (at once, `lead` ms before the server asks the proxy for the move), `before`
//!   (`from` + try × `step` ms from there, so around the move's start), `config` (as the configuration
//!   starts), `gap` (as it ends, before the login), `login` (right behind the login), `later` (300 ms
//!   behind it), or `storm` (from before the move until behind it, one selection and one line after
//!   the other).
//! - `kind`: `kept` (a line for `slot`, which the fleet selected on the server before), `late` (a
//!   selection of `slot` and the line for it, by a hook that saw the server before), `fresh` (the same
//!   by a hook that begins now), `user` (a line for no slot), or `hook` (a line, a selection and a line
//!   for that, as one hook of a script makes them, which begins now).
//!
//! Whatever a mode asks for carries the session's game as its hook began, as fleet-runtime hands it
//! over; a `user`'s line carries none.
//! - `on`: what the server before is busy with: `close` or `click` (it stands still in that one for
//!   1.5 s, and the line waits for its reply), `stall` (it stands still for 1.5 s), `quick` (a click
//!   it answers at once), `menu` (one is open) or `none`.

use std::collections::BTreeMap;
use std::sync::atomic::AtomicU64;

use azalea::packet::config::ReceiveConfigPacketEvent;
use azalea::protocol::packets::config::ClientboundConfigPacket;
use fleet_core::mc::{Game, SessionError};
use fleet_core::mode::HotbarSlot;
use tokio::sync::watch;

use super::*;

/// What the bot's connection carried, in its order: what matters for a move.
#[derive(Clone, Debug)]
pub struct Seen {
    at: Instant,
    /// Which of the App's frames it was.
    frame: u64,
    what: String,
}

#[derive(Resource, Clone)]
pub struct Wire {
    seen: Arc<Mutex<Vec<Seen>>>,
    frame: Arc<AtomicU64>,
    told: watch::Sender<usize>,
}

impl Default for Wire {
    fn default() -> Self {
        Self { seen: Arc::default(), frame: Arc::default(), told: watch::Sender::new(0) }
    }
}

impl Wire {
    fn note(&self, what: String) {
        let mut seen = self.seen.lock().unwrap();
        seen.push(Seen { at: Instant::now(), frame: self.frame.load(Relaxed), what });
        self.told.send_replace(seen.len());
    }

    pub fn len(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    fn since(&self, mark: usize) -> Vec<Seen> {
        self.seen.lock().unwrap()[mark..].to_vec()
    }

    /// What it was since `mark`, in its order.
    pub fn words(&self, mark: usize) -> Vec<String> {
        self.since(mark).into_iter().map(|seen| seen.what).collect()
    }

    /// The translator's messages to the agent since `mark`.
    pub fn told(&self, mark: usize) -> Vec<(Instant, Vec<u8>)> {
        let bytes = |what: &str| what.strip_prefix("in translator ")?.split(' ').map(|byte| byte.parse().ok()).collect::<Option<Vec<u8>>>();
        self.since(mark).iter().filter_map(|seen| Some((seen.at, bytes(&seen.what)?))).collect()
    }

    fn find(&self, mark: usize, what: &str) -> Option<Seen> {
        self.seen.lock().unwrap()[mark..].iter().find(|seen| seen.what.starts_with(what)).cloned()
    }

    /// Waits for `what` after `mark`, and is told of it in the frame that read it.
    async fn comes(&self, mark: usize, what: &str, within: Duration) -> Option<Seen> {
        let mut told = self.told.subscribe();
        let deadline = tokio::time::Instant::now() + within;
        loop {
            if let Some(seen) = self.find(mark, what) {
                return Some(seen);
            }
            if tokio::time::timeout_at(deadline, told.changed()).await.is_err() {
                return None;
            }
        }
    }
}

/// Puts the wire into the bot's App.
pub fn watches(app: &mut App, wire: &Wire) {
    app.insert_resource(wire.clone()).add_systems(Update, reads).add_observer(writes);
}

fn reads(wire: Res<Wire>, mut config: MessageReader<ReceiveConfigPacketEvent>, mut game: MessageReader<ReceiveGamePacketEvent>) {
    wire.frame.fetch_add(1, Relaxed);
    let configured: Vec<_> = config.read().filter(|received| matches!(&*received.packet, ClientboundConfigPacket::FinishConfiguration(_))).collect();
    let mut finished = !configured.is_empty();
    let mut game: Vec<_> = game.read().collect();
    // Within a frame the packets of the two states come in two queues: the configuration's ended
    // before the game's that follow no start of one.
    let started = game.iter().position(|received| matches!(&*received.packet, ClientboundGamePacket::StartConfiguration(_)));
    let behind = game.split_off(started.map_or(0, |at| at + 1));
    for (part, received) in game.into_iter().map(|received| (0, received)).chain(behind.into_iter().map(|received| (1, received))) {
        if part == 1 && std::mem::take(&mut finished) {
            wire.note("in finish_configuration".into());
        }
        wire.note(match &*received.packet {
            ClientboundGamePacket::StartConfiguration(_) => "in start_configuration".into(),
            ClientboundGamePacket::Login(_) => "in login".into(),
            ClientboundGamePacket::SetHeldSlot(held) => format!("in held {}", held.slot),
            ClientboundGamePacket::AwardStats(_) => "in statistics".into(),
            ClientboundGamePacket::OpenScreen(open) => format!("in opens {}", open.container_id),
            ClientboundGamePacket::ContainerClose(_) => "in closes".into(),
            ClientboundGamePacket::Respawn(_) => "in respawn".into(),
            ClientboundGamePacket::CustomPayload(told) if told.identifier.to_string() == "afkfleet:translator" => {
                format!("in translator {}", told.data.iter().map(u8::to_string).collect::<Vec<_>>().join(" "))
            }
            _ => continue,
        });
    }
    if finished {
        wire.note("in finish_configuration".into());
    }
}

fn writes(on: On<SendGamePacketEvent>, wire: Res<Wire>) {
    wire.note(match &on.packet {
        ServerboundGamePacket::ClientCommand(command) if matches!(command.action, ClientCommand::RequestStats) => "out statistics?".into(),
        ServerboundGamePacket::SetCarriedItem(held) => format!("out held {}", held.slot),
        ServerboundGamePacket::ChatCommand(command) => format!("out /{}", command.command),
        ServerboundGamePacket::ContainerClick(click) => format!("out click {}", click.slot_num),
        ServerboundGamePacket::ContainerClose(_) => "out close".into(),
        _ => return,
    });
}

/// What lies in the hotbar on the first server, and on the second.
const ITEMS: [[&str; 9]; 2] = [
    ["DIAMOND", "EMERALD", "GOLD_INGOT", "IRON_INGOT", "COAL", "REDSTONE", "LAPIS_LAZULI", "QUARTZ", "COPPER_INGOT"],
    ["DIRT", "GRAVEL", "SAND", "CLAY_BALL", "FLINT", "BRICK", "SNOWBALL", "STICK", "BONE"],
];
/// The slot the fleet selects beside the one that's asked about.
const BESIDE: u8 = 8;
const STANDS_STILL: u64 = 1500;

const fn server(second: bool) -> &'static str {
    if second { "second" } else { "lobby" }
}

/// `command` on the server the bot is on, or on the other one.
async fn on(second: bool, command: &str) -> String {
    docker(&["exec", if second { "afkfleet-s7-second-1" } else { "afkfleet-s7-paper-1" }, "rcon", command]).await
}

fn hotbar(slot: u8) -> HotbarSlot {
    HotbarSlot::try_from(slot).unwrap()
}

/// One line the bot was given.
struct Line {
    id: String,
    /// The slot it's meant for.
    meant: Option<u8>,
    /// Which server it's meant for: the one the bot was on, or was on its way to, when its slot was
    /// selected.
    meant_on: bool,
    /// When the line was given to the session, and what it said when.
    given: Instant,
    answer: Result<(), SessionError>,
    took: Duration,
}

/// Where a line was run, by the servers' logs: the server, the slot and the item.
type Ran = BTreeMap<String, Vec<(bool, u8, String)>>;

async fn ran(since: &str) -> Ran {
    let mut ran = Ran::new();
    for second in [false, true] {
        let log = docker(&["logs", "--since", since, if second { "afkfleet-s7-second-1" } else { "afkfleet-s7-paper-1" }]).await;
        for line in log.lines().filter(|line| line.contains("s7-ran ")) {
            let field = |name: &str| line.split(' ').find_map(|field| field.strip_prefix(name)).unwrap_or_default();
            ran.entry(field("id=").to_owned()).or_default().push((second, field("slot=").parse().unwrap_or(99), field("item=").to_owned()));
        }
    }
    ran
}

impl Line {
    /// What became of it.
    fn verdict(&self, ran: &Ran) -> String {
        match (&self.answer, ran.get(&self.id).map(Vec::as_slice)) {
            (Err(error), None) => format!("not sent, {error:?}"),
            (Ok(()), None) => "SENT, RUN NOWHERE".into(),
            (answer, Some([(on, slot, item)])) => {
                let told = if answer.is_ok() { "" } else { ", THOUGH THE ANSWER WAS NO" };
                let right = ITEMS[usize::from(*on)][usize::from(*slot).min(8)].eq_ignore_ascii_case(item);
                let which = match self.meant {
                    None => "with the slot the bot has".into(),
                    Some(meant) if meant != *slot => format!("WITH THE WRONG SLOT {slot}, not {meant}"),
                    Some(_) if self.meant_on != *on => "with THE OTHER SERVER'S ITEM in the right slot".into(),
                    Some(_) => "with the right item".into(),
                };
                format!("run on {} {which}{}{told}", if self.meant_on == *on { "its server" } else { "the next server" }, if right { "" } else { ", AN UNKNOWN ITEM" })
            }
            (_, Some(more)) => format!("RUN {} TIMES: {more:?}", more.len()),
        }
    }
}

struct Case<'a>(BTreeMap<&'a str, &'a str>);

impl<'a> Case<'a> {
    fn of(how: &'a str) -> Self {
        Self(how.split(',').filter(|part| !part.is_empty()).map(|part| part.split_once('=').expect("key=value")).collect())
    }

    fn word(&self, key: &str, otherwise: &'a str) -> &'a str {
        self.0.get(key).copied().unwrap_or(otherwise)
    }

    fn number<T: std::str::FromStr>(&self, key: &str, otherwise: T) -> T {
        self.0.get(key).map_or(otherwise, |text| text.parse().ok().expect("a number"))
    }
}

impl Bot {
    /// A selection by a hook that `seen` the game.
    async fn select(&self, seen: Game, slot: u8) -> Result<(), SessionError> {
        self.session.perform_in(seen, GameAction::SelectHotbarSlot { slot: hotbar(slot) }).await
    }

    /// A line by a hook that `seen` the game and means it for a slot, or a user's, for neither.
    async fn line(&self, id: String, seen: Option<Game>, meant: Option<u8>, meant_on: bool) -> Line {
        let given = Instant::now();
        let text = ChatMessage::try_from(format!("/hand {id}").as_str()).unwrap();
        let answer = match seen {
            Some(seen) => self.session.send_chat_in(seen, text, meant.map(hotbar)).await,
            None => self.session.send_chat(text, meant.map(hotbar)).await,
        };
        Line { id, meant, meant_on, given, answer, took: given.elapsed() }
    }

    /// The proxy moves the bot, and nothing else happens.
    async fn goes_over(&self) {
        let here = ON_SECOND.load(Relaxed);
        let mark = self.wire.len();
        on(here, &format!("s7 connect {} {} 0", self.name, server(!here))).await;
        let login = self.wire.comes(mark, "in login", WITHIN).await;
        assert!(login.is_some(), "the proxy didn't move the bot: {:?}", self.wire.since(mark));
        ON_SECOND.store(!here, Relaxed);
        self.wire.comes(mark, "in held", WITHIN).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    /// Two screens opened, clicked in and closed: whether the server's answers count.
    async fn menus_work(&self) -> String {
        let mut said = Vec::new();
        for round in 1..=2 {
            let asked = Instant::now();
            let _ = self.session.send_chat(ChatMessage::try_from("/menu six").unwrap(), None).await;
            let (open, screen) = self.screen_where(|screen| screen.title().as_str() == "Menu six" && filled(screen.own()).0 > 0).await;
            let Some(screen) = screen.filter(|_| open) else {
                said.push(format!("{round}: NO SCREEN after {:.0?}", asked.elapsed()));
                continue;
            };
            let mark = self.mark();
            let sent = self.session.menu(MenuCommand::Act(MenuAction::Click(Click::on(&screen, ClickKind::Left, 7).unwrap()))).await;
            // The menu cancels every click and puts the item back, so `rejected` is the server's answer.
            said.push(match self.event(mark, |event| matches!(event, SessionEvent::Clicked(_))).await {
                Some((_, SessionEvent::Clicked(result))) => format!("{round}: click {}", result.fate),
                _ => format!("{round}: NO FATE ({sent:?})"),
            });
            let _ = self.session.menu(MenuCommand::Close(screen.id())).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        said.join(", ")
    }

    pub async fn crossing(&self, how: &str) {
        let case = Case::of(how);
        let (when, kind, busy_with) = (case.word("when", "before"), case.word("kind", "fresh"), case.word("on", "none"));
        let (slot, saved): (u8, u8) = (case.number("slot", 0), case.number("saved", 4));
        let tries: usize = case.number("tries", 10);
        // How long every tick of the next server takes: its login comes that much later.
        let busy: u64 = case.number("busy", 0);
        let (lead, from, step): (u64, u64, u64) = (case.number("lead", 600), case.number("from", 300), case.number("step", 60));
        let checks_menus = case.word("menus", if busy_with == "none" { "no" } else { "yes" }) == "yes";
        // Both servers know the bot, its things and the slot it comes back to.
        for second in [false, true] {
            on(second, &format!("op {}", self.name)).await;
            on(second, &format!("s7 saves {saved}")).await;
            on(second, "s7 delay 0").await;
            on(second, "harness busy 0").await;
        }
        for _ in 0..2 {
            let here = ON_SECOND.load(Relaxed);
            on(here, &format!("s7 hotbar {} {}", self.name, ITEMS[usize::from(here)].join(" "))).await;
            self.goes_over().await;
        }
        let since = docker(&["exec", "afkfleet-s7-paper-1", "date", "+%s"]).await;
        let first = self.wire.len();
        let mut tally = BTreeMap::<String, usize>::new();
        let mut tried = Vec::new();
        for attempt in 0..tries {
            let here = ON_SECOND.load(Relaxed);
            on(!here, &format!("harness busy {busy}")).await;
            // The slot the fleet selected last on this server, and the server said that it has it.
            let before = if kind == "kept" || kind == "user" { slot } else { BESIDE };
            let saw = self.session.game();
            let ready = self.select(saw, before).await;
            let proven = self.line(format!("prep{attempt}"), Some(saw), Some(before), here).await;
            if ready.is_err() || proven.answer.is_err() {
                self.say(&format!("try {attempt}: not ready: {ready:?} {:?}", proven.answer));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
            let mut screen = None;
            if matches!(busy_with, "close" | "click" | "quick" | "menu") {
                let _ = self.session.send_chat(ChatMessage::try_from("/menu six").unwrap(), None).await;
                screen = self.screen_where(|screen| screen.title().as_str() == "Menu six" && filled(screen.own()).0 > 0).await.1;
                if screen.is_none() {
                    self.say(&format!("try {attempt}: no menu opened to begin with"));
                }
            }
            if matches!(busy_with, "close" | "click") {
                on(here, &format!("s7 delay {STANDS_STILL}")).await;
            }
            let (mark, events) = (self.wire.len(), self.mark());
            on(here, &format!("s7 connect {} {} {lead}", self.name, server(!here))).await;
            if busy_with == "stall" {
                on(here, &format!("s7 stall {STANDS_STILL}")).await;
                // From its next tick on.
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            let returned = Instant::now();
            // What the bot does in a screen, right ahead of the line.
            let act = async |attempt: usize| {
                if busy_with == "quick" {
                    tokio::time::sleep(Duration::from_millis(from + step * attempt as u64)).await;
                }
                let Some(screen) = &screen else { return };
                let command = match busy_with {
                    "close" => MenuCommand::Close(screen.id()),
                    "click" | "quick" => MenuCommand::Act(MenuAction::Click(Click::on(screen, ClickKind::Left, 5).unwrap())),
                    _ => return,
                };
                if let Err(error) = self.session.menu(command).await {
                    self.say(&format!("try {attempt}: the {busy_with} wasn't sent, {error:?}"));
                }
            };
            if when != "before" {
                act(attempt).await;
            }
            match when {
                "before" => {
                    if busy_with != "quick" {
                        tokio::time::sleep_until((returned + Duration::from_millis(from + step * attempt as u64)).into()).await;
                    }
                    act(attempt).await;
                }
                "config" => drop(self.wire.comes(mark, "in start_configuration", WITHIN).await),
                "gap" => drop(self.wire.comes(mark, "in finish_configuration", WITHIN).await),
                "login" => drop(self.wire.comes(mark, "in login", WITHIN).await),
                "later" => {
                    self.wire.comes(mark, "in login", WITHIN).await;
                    tokio::time::sleep(Duration::from_millis(300)).await;
                }
                "now" | "storm" => {}
                other => panic!("no such time: {other}"),
            }
            // From the configuration's start on, what the fleet selects is for the next server.
            let now_on = || if self.wire.find(mark, "in start_configuration").is_some() { !here } else { here };
            let mut lines = Vec::new();
            match (when, kind) {
                ("storm", _) => {
                    let (mut round, mut end) = (0u32, None);
                    let hurry = returned + WITHIN;
                    while end.is_none_or(|end| Instant::now() < end) && Instant::now() < hurry {
                        let slot = if round % 2 == 0 { slot } else { BESIDE };
                        let (seen, meant_on) = (self.session.game(), now_on());
                        // A hook whose selection wasn't made sends no line behind it.
                        if self.select(seen, slot).await.is_ok() {
                            lines.push(self.line(format!("t{attempt}r{round}"), Some(seen), Some(slot), meant_on).await);
                        }
                        round += 1;
                        // As a script's hooks, a tick apart.
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        if end.is_none() {
                            end = self.wire.find(mark, "in login").map(|login| login.at + Duration::from_millis(1500));
                        }
                    }
                }
                (_, "kept") => lines.push(self.line(format!("t{attempt}"), Some(saw), Some(slot), here).await),
                (_, "user") => lines.push(self.line(format!("t{attempt}"), None, None, now_on()).await),
                (_, "fresh" | "late") => {
                    let (seen, meant_on) = if kind == "late" { (saw, here) } else { (self.session.game(), now_on()) };
                    match self.select(seen, slot).await {
                        Ok(()) => lines.push(self.line(format!("t{attempt}"), Some(seen), Some(slot), meant_on).await),
                        Err(error) => *tally.entry(format!("the selection failed, {error:?}: no line")).or_default() += 1,
                    }
                }
                (_, "hook") => {
                    let (seen, meant_on) = (self.session.game(), now_on());
                    lines.push(self.line(format!("t{attempt}a"), Some(seen), Some(BESIDE), meant_on).await);
                    let selected = Instant::now();
                    match self.select(seen, slot).await {
                        Ok(()) => {
                            println!("    try {attempt}: the selection took {:.0?}", selected.elapsed());
                            lines.push(self.line(format!("t{attempt}b"), Some(seen), Some(slot), meant_on).await);
                        }
                        Err(error) => *tally.entry(format!("the selection behind the line failed, {error:?}: no line")).or_default() += 1,
                    }
                }
                (_, "none") => {}
                (_, other) => panic!("no such line: {other}"),
            }
            let moved = self.wire.comes(mark, "in login", WITHIN).await;
            if moved.is_none() {
                self.say(&format!("try {attempt}: THE BOT WASN'T MOVED: {:?}", self.wire.since(mark)));
                break;
            }
            ON_SECOND.store(!here, Relaxed);
            tokio::time::sleep(Duration::from_millis(400 + busy)).await;
            on(!here, "harness busy 0").await;
            let fates: Vec<_> = self.since(events).into_iter().filter_map(|(_, event)| match event {
                SessionEvent::Clicked(result) => Some(result.fate.to_string()),
                _ => None,
            }).collect();
            let mut notes = Vec::new();
            if !fates.is_empty() {
                notes.push(format!("the click on its way: {}", fates.join(" ")));
            }
            let at = |what: &str| self.wire.find(mark, what);
            if let (Some(reply), Some(start)) = (at("in statistics"), at("in start_configuration")) {
                if busy_with == "quick" {
                    notes.push(if reply.frame == start.frame { "the reply in the configuration's own frame".into() }
                        else if reply.frame < start.frame { "the reply before it".into() } else { "no reply before the move".to_owned() });
                }
            }
            if matches!(busy_with, "close" | "click") {
                on(here, "s7 delay 0").await;
            }
            if checks_menus {
                notes.push(format!("on the next server {}", self.menus_work().await));
            }
            for note in &notes {
                *tally.entry(note.clone()).or_default() += 1;
            }
            tried.push((attempt, here, mark, returned, lines, notes));
        }
        // What the servers ran is read once, when all is over.
        let ran = ran(&since).await;
        let sent_first = format!("cross {how}");
        for (attempt, here, mark, returned, lines, notes) in &tried {
            let ms = |at: Instant, zero: Instant| if at >= zero { format!("+{}", (at - zero).as_millis()) } else { format!("-{}", (zero - at).as_millis()) };
            let start = self.wire.find(*mark, "in start_configuration").map_or(*returned, |seen| seen.at);
            let phase = |what: &str| self.wire.find(*mark, what).map_or("?".into(), |seen| ms(seen.at, start));
            println!(
                "    try {attempt} from {}: the configuration at 0 ms, over at {}, the login at {}, the held slot at {}; {}",
                server(*here), phase("in finish_configuration"), phase("in login"), phase("in held"), notes.join("; ")
            );
            for line in lines {
                let verdict = line.verdict(&ran);
                let place = ran.get(&line.id).map_or(String::new(), |places| format!(" {places:?}"));
                println!("      line {} for slot {:?}, given at {} ms, answered after {:.0?}: {verdict}{place}", line.id, line.meant, ms(line.given, start), line.took);
                *tally.entry(verdict).or_default() += 1;
            }
        }
        self.say(&format!("{sent_first}: {} moves", tried.len()));
        for (what, times) in &tally {
            println!("    {times:4} x {what}");
        }
        // Every packet that matters, for whoever wants to look again.
        if let Some(path) = std::env::var_os("S7_WIRE") {
            use std::io::Write as _;
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
            let _ = writeln!(file, "=== {sent_first}");
            let seen = self.wire.since(first);
            let zero = seen.first().map_or_else(Instant::now, |seen| seen.at);
            for one in &seen {
                let _ = writeln!(file, "{:9.1} ms, frame {}: {}", (one.at - zero).as_secs_f64() * 1000.0, one.frame, one.what);
            }
        }
    }
}
