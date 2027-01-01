//! Spike S2 (Plan.md P18.2): one bot of fleet-mc's own session code, run through the same
//! steps on a direct connection and through the Bedrock chain. Throwaway: no lints, no tests.
//!
//! `s2-bot <label> <address> <name on the server> <step>…`, the rig already up. It connects as
//! `AfkBot1`; the server calls it `AfkBot1` directly and `.AfkBot1` through Floodgate. Server-side
//! facts come from the harness's `rcon`, run in the rig's own container.
//!
//! Every wait is bounded, and a step that doesn't work is a line of the output, never an abort:
//! what doesn't work is what the spike is for.

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fleet_core::chat::ChatMessage;
use fleet_core::id::BotId;
use fleet_core::mc::{
    ConnectParams, MenuCommand, MinecraftConnector as _, SessionCredentials, SessionEvent,
    SessionEvents as _, SessionHandle as _,
};
use fleet_core::mode::GameAction;
use fleet_core::net::TargetPolicy;
use fleet_core::script::menu::{
    Click, ClickKind, Item, MenuAction, PerTick, Screen, ShiftBatch, Slot,
};
use fleet_core::script::{Input, Key, MouseButton, Position};
use fleet_mc::{AzaleaConnector, McConfig, McSession};

/// The rig's server container (compose project `afkfleet-s2`).
const PAPER: &str = "afkfleet-s2-paper-1";
const WITHIN: Duration = Duration::from_secs(12);

type Events = Arc<Mutex<Vec<(Instant, SessionEvent)>>>;

struct Bot {
    label: String,
    /// The bot's name on the server.
    name: String,
    session: McSession,
    events: Events,
    /// The server's log line count when the step began.
    logged: std::sync::atomic::AtomicUsize,
}

async fn docker(args: &[&str]) -> String {
    let run = tokio::process::Command::new("docker").args(args).output();
    match tokio::time::timeout(Duration::from_secs(30), run).await {
        Ok(Ok(out)) => {
            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
            if !out.status.success() {
                text.push_str(&String::from_utf8_lossy(&out.stderr));
            }
            text.trim().to_owned()
        }
        other => format!("docker failed: {other:?}"),
    }
}

async fn rcon(command: &str) -> String {
    docker(&["exec", PAPER, "rcon", command]).await
}

/// Connects account number `n` and collects its events for as long as the process runs.
async fn connect(connector: &AzaleaConnector, address: &str, account: &str, n: u32) -> Option<(McSession, Events)> {
    let params = ConnectParams {
        bot_id: format!("018bcfe5-6800-7bab-abab-{n:012x}").parse::<BotId>().unwrap(),
        server: address.parse().unwrap(),
        credentials: SessionCredentials::Offline { username: account.parse().unwrap() }.into(),
        connect_timeout: Duration::from_secs(45),
    };
    let started = Instant::now();
    let (session, mut stream) = connector.connect(params).await.expect("a host thread");
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let who = account.to_owned();
    tokio::spawn(async move {
        while let Some(event) = stream.next().await {
            if !matches!(event, SessionEvent::Chat(_) | SessionEvent::MenuUpdated(_)) {
                println!("  [{who}] event {event:?}");
            }
            sink.lock().unwrap().push((Instant::now(), event));
        }
        println!("  [{who}] the session's events ended");
    });
    let joined = until(Duration::from_secs(50), || {
        events.lock().unwrap().iter().any(|(_, event)| {
            matches!(event, SessionEvent::Joined | SessionEvent::ConnectionFailed(_) | SessionEvent::Disconnected(_))
        })
    })
    .await;
    let ok = events.lock().unwrap().iter().any(|(_, event)| *event == SessionEvent::Joined);
    println!("  [{account}] joined={ok} answered={joined} after {:?}", started.elapsed());
    ok.then_some((session, events))
}

async fn until(within: Duration, done: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if done() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    done()
}

fn item(item: &Item) -> String {
    let mut out = format!("{} x{} name={:?}", item.id().as_str(), item.count(), item.name().as_str());
    let lore: Vec<_> = item.lore().lines().iter().map(|line| line.as_str().to_owned()).collect();
    if !lore.is_empty() {
        let _ = write!(out, " lore={lore:?}");
    }
    if let Some(potion) = item.potion() {
        let _ = write!(out, " potion={}", potion.as_str());
    }
    for (kind, level) in item.enchantments().iter().chain(item.stored_enchantments().iter()) {
        let _ = write!(out, " ench={}:{level}", kind.as_str());
    }
    let _ = write!(out, " data={}B", item.data().len());
    out
}

fn dump(screen: &Screen) -> String {
    let mut out = format!(
        "kind={} title={:?} own_slots={} state={}\n",
        screen.kind().as_str(),
        screen.title().as_str(),
        screen.kind().own_slots(),
        screen.state().get()
    );
    for slot in screen.own().chain(screen.player()) {
        if let Some(held) = slot.item() {
            let _ = writeln!(out, "    slot {:2}: {}", slot.index(), item(held));
        }
    }
    out
}

fn filled<'a>(slots: impl Iterator<Item = &'a Slot>) -> (usize, u32) {
    slots.filter_map(Slot::item).fold((0, 0), |(stacks, items), one| (stacks + 1, items + one.count().get()))
}

impl Bot {
    fn say(&self, what: &str) {
        println!("S2 {} {what}", self.label);
    }

    fn mark(&self) -> usize {
        self.events.lock().unwrap().len()
    }

    fn since(&self, mark: usize) -> Vec<(Instant, SessionEvent)> {
        self.events.lock().unwrap()[mark..].to_vec()
    }

    fn alive(&self) -> bool {
        !self.events.lock().unwrap().iter().any(|(_, event)| matches!(event, SessionEvent::Disconnected(_)))
    }

    async fn event(&self, mark: usize, wanted: impl Fn(&SessionEvent) -> bool) -> Option<(Instant, SessionEvent)> {
        until(WITHIN, || self.since(mark).iter().any(|(_, event)| wanted(event))).await;
        self.since(mark).into_iter().find(|(_, event)| wanted(event))
    }

    async fn chat(&self, text: &str) {
        let sent = self.session.send_chat(ChatMessage::try_from(text).unwrap()).await;
        if sent.is_err() {
            self.say(&format!("sending {text:?}: {sent:?}"));
        }
    }

    async fn act(&self, action: GameAction) {
        let done = self.session.perform(action.clone()).await;
        if done.is_err() {
            self.say(&format!("{action:?}: {done:?}"));
        }
    }

    async fn at(&self) -> Option<Position> {
        self.session.observe().await.ok().map(|seen| seen.facts.bot().position)
    }

    async fn screen(&self) -> Option<Screen> {
        self.session.observe().await.ok().and_then(|seen| seen.menu.screen)
    }

    /// Waits for the open screen to satisfy `done`; gives what is open in the end.
    async fn screen_where(&self, done: impl Fn(&Screen) -> bool) -> (bool, Option<Screen>) {
        let deadline = Instant::now() + WITHIN;
        loop {
            let open = self.screen().await;
            if open.as_ref().is_some_and(&done) {
                return (true, open);
            }
            if Instant::now() > deadline {
                return (false, open);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Runs `command` and waits for the screen it opens, with its content.
    async fn open(&self, command: &str, title: &str) -> Option<Screen> {
        let asked = Instant::now();
        self.chat(command).await;
        self.opened(asked, command, title).await
    }

    async fn opened(&self, asked: Instant, by: &str, title: &str) -> Option<Screen> {
        let (ready, open) = self
            .screen_where(|screen| {
                let shown = screen.title().as_str();
                (shown == title || shown == format!("container.{}", title.to_lowercase())) && filled(screen.own()).0 > 0
            })
            .await;
        match &open {
            Some(screen) => self.say(&format!(
                "{by}: screen {:?} kind={} content={ready} after {:?}",
                screen.title().as_str(), screen.kind().as_str(), asked.elapsed()
            )),
            None => self.say(&format!("{by}: NO SCREEN after {:?}", asked.elapsed())),
        }
        open
    }

    /// Sends `action` and waits for its fate.
    async fn send(&self, what: &str, action: MenuAction) -> bool {
        let mark = self.mark();
        let sent = Instant::now();
        let given = self.session.menu(MenuCommand::Act(action)).await;
        if given.is_err() {
            self.say(&format!("{what}: not sent, {given:?}"));
            return false;
        }
        match self.event(mark, |event| matches!(event, SessionEvent::Clicked(_))).await {
            Some((at, SessionEvent::Clicked(result))) => {
                self.say(&format!("{what}: fate {} after {:?}", result.fate, at - sent));
            }
            _ => self.say(&format!("{what}: NO FATE within {WITHIN:?}")),
        }
        true
    }

    async fn click(&self, what: &str, screen: &Screen, kind: ClickKind, slot: u16) -> bool {
        match Click::on(screen, kind, slot) {
            Ok(click) => self.send(what, MenuAction::Click(click)).await,
            Err(refused) => {
                self.say(&format!("{what}: refused {refused:?}"));
                false
            }
        }
    }

    async fn close(&self, what: &str) {
        let Some(open) = self.screen().await else {
            self.say(&format!("{what}: nothing open to close"));
            return;
        };
        let asked = Instant::now();
        let given = self.session.menu(MenuCommand::Close(open.id())).await;
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let state = self.server_state().await;
        self.say(&format!("{what}: close {given:?}, asked {:?} ago; the server has {state}", asked.elapsed()));
    }

    async fn server_state(&self) -> String {
        rcon(&format!("harness state {}", self.name)).await
    }

    /// How many of `kind` the server has in the bot's inventory.
    async fn server_count(&self, kind: &str) -> u32 {
        let state = self.server_state().await;
        state
            .split_once(&format!("minecraft:{kind}="))
            .and_then(|(_, rest)| rest.split([',', '}']).next()?.trim().parse().ok())
            .unwrap_or(0)
    }

    /// What the harness logged of the bot in this step, a line each.
    async fn log(&self, what: &str) -> Vec<String> {
        let out = docker(&["logs", PAPER]).await;
        out.lines()
            .skip(self.logged.load(std::sync::atomic::Ordering::Relaxed))
            .filter(|line| line.contains(what) && line.contains(&format!("player={} ", self.name)))
            .map(|line| line.split_once("harness-").map_or(line, |(_, rest)| rest).to_owned())
            .collect()
    }

    async fn show_log(&self, what: &str) {
        let lines = self.log(what).await;
        self.say(&format!("the server's log has {} {what} lines", lines.len()));
        for line in lines.iter().take(12) {
            println!("    {line}");
        }
    }

    // --- The steps -----------------------------------------------------------------------

    async fn identity(&self) {
        self.say(&format!("list: {}", rcon("list uuids").await));
        self.say(&format!("{}", rcon(&format!("data get entity {} UUID", self.name)).await));
        self.say(&format!("{}", rcon(&format!("data get entity {} Pos", self.name)).await));
        self.say(&format!("the bot sees itself at {:?}", self.at().await));
    }

    async fn afk(&self, seconds: u64) {
        let mark = self.mark();
        let started = Instant::now();
        let first = self.at().await;
        self.say(&format!("afk for {seconds} s from {first:?}; server {}", rcon(&format!("data get entity {} Pos", self.name)).await));
        let mut furthest = 0.0f64;
        let mut unseen = 0;
        while started.elapsed() < Duration::from_secs(seconds) && self.alive() {
            tokio::time::sleep(Duration::from_secs(5)).await;
            match (first, self.at().await) {
                (Some(from), Some(now)) => furthest = furthest.max(from.distance_to(now)),
                _ => unseen += 1,
            }
        }
        let others = self.since(mark).iter().filter(|(_, event)| !matches!(event, SessionEvent::Chat(_))).count();
        self.say(&format!(
            "afk done after {:?}: connected={} furthest from the start={furthest:.4} blocks, snapshots missed={unseen}, events other than chat={others}; server {}",
            started.elapsed(), self.alive(), rcon(&format!("data get entity {} Pos", self.name)).await
        ));
    }

    /// The small things an AFK mode does, and a walk.
    async fn moves(&self) {
        let place = |text: String| text.rsplit_once(": ").map_or(text.clone(), |(_, data)| data.to_owned());
        rcon(&format!("tp {} 0.5 -60 0.5 0 0", self.name)).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.act(GameAction::Turn { yaw: 90.0, pitch: 10.0 }).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.say(&format!("turned by 90, 10: server has {}", place(rcon(&format!("data get entity {} Rotation", self.name)).await)));
        self.act(GameAction::SwingArm).await;
        self.act(GameAction::Jump).await;
        self.act(GameAction::Press(Input::Key(Key::Sneak))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.say(&format!("sneak pressed: {}", self.server_state().await));
        self.act(GameAction::Release(Input::Key(Key::Sneak))).await;
        self.act(GameAction::Press(Input::Key(Key::Forward))).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.act(GameAction::Release(Input::Key(Key::Forward))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.say(&format!("walked 2 s: bot at {:?}, server has {}", self.at().await, place(rcon(&format!("data get entity {} Pos", self.name)).await)));
        rcon(&format!("tp {} 0.5 -60 0.5 0 0", self.name)).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.say(&format!("after a teleport back: bot at {:?}", self.at().await));
    }

    async fn talk(&self, connector: &AzaleaConnector) {
        let mark = self.mark();
        self.chat("hello from the bot").await;
        self.chat("/balance").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        rcon("say a line from the console").await;
        rcon(&format!("tellraw {} {{\"text\":\"You earned $1,234.50\",\"color\":\"green\"}}", self.name)).await;
        // Another player, on a direct connection.
        if let Some((friend, _)) = connect(connector, "127.0.0.1:25570", "Friend1", 900).await {
            let _ = friend.send_chat(ChatMessage::try_from("hi there, bot").unwrap()).await;
            let _ = friend.send_chat(ChatMessage::try_from(format!("/tell {} a whisper", self.name).as_str()).unwrap()).await;
            tokio::time::sleep(Duration::from_secs(2)).await;
            friend.disconnect().await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        for (_, event) in self.since(mark) {
            if let SessionEvent::Chat(chat) = event {
                self.say(&format!("heard kind={} sender={:?} text={:?}", chat.kind().as_str(), chat.sender().map(|sender| sender.name().to_owned()), chat.text()));
            }
        }
        let out = docker(&["logs", "--since", "15s", PAPER]).await;
        for line in out.lines().filter(|line| line.contains("hello from the bot") || line.contains("issued server command")) {
            self.say(&format!("server log: {line}"));
        }
    }

    /// `/balance` and its answer: a command's round trip.
    async fn latency(&self, rounds: usize) {
        let mut took = Vec::new();
        for _ in 0..rounds {
            let mark = self.mark();
            let sent = Instant::now();
            self.chat("/balance").await;
            let heard = self.event(mark, |event| matches!(event, SessionEvent::Chat(chat) if chat.text().starts_with("Balance"))).await;
            if let Some((at, _)) = heard {
                took.push(at - sent);
            }
            tokio::time::sleep(Duration::from_millis(1100)).await;
        }
        took.sort();
        let pick = |share: usize| took.get(took.len().saturating_sub(1) * share / 100);
        self.say(&format!("round trip of {} of {rounds} commands: median {:?}, 90% {:?}, worst {:?}", took.len(), pick(50), pick(90), pick(100)));
    }

    async fn clean(&self) {
        rcon(&format!("clear {}", self.name)).await;
        rcon("harness reset").await;
        rcon(&format!("harness money {} 100000", self.name)).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    /// Point 3: a 54-slot and a 27-slot menu, as the bot sees them.
    async fn menus(&self) {
        self.clean().await;
        rcon("harness fill 8").await;
        rcon("harness list Seller1 1234.5 minecraft:diamond_sword[enchantments={\"minecraft:sharpness\":5},custom_name={\"text\":\"Blade\",\"color\":\"red\"},lore=[\"Old line\"]]").await;
        if let Some(screen) = self.open("/ah", "Auction House").await {
            println!("{}", dump(&screen));
        }
        self.show_log("harness-open").await;
        self.close("the 54-slot menu").await;
        rcon(&format!("item replace entity {} weapon.mainhand with minecraft:diamond_sword[enchantments={{\"minecraft:sharpness\":5}}]", self.name)).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        if let Some(screen) = self.open("/ah sell 1234.50", "Confirm Listing").await {
            println!("{}", dump(&screen));
        }
        self.close("the 27-slot menu").await;
    }

    async fn give(&self, slot: usize, what: &str) {
        let place = if slot < 27 { format!("inventory.{slot}") } else { format!("hotbar.{}", slot - 27) };
        rcon(&format!("item replace entity {} {place} with minecraft:{what}", self.name)).await;
    }

    /// The first slot holding `id`; or, where the bot sees none, the one the rig put it in.
    fn held_or(&self, what: &str, screen: &Screen, id: &str, given: u16) -> u16 {
        Self::holding(screen, id).first().copied().unwrap_or_else(|| {
            let slot = screen.kind().own_slots() + given;
            self.say(&format!("{what}: the bot sees none in its inventory; clicking slot {slot}, where the server has it"));
            slot
        })
    }

    fn holding(screen: &Screen, id: &str) -> Vec<u16> {
        screen
            .player()
            .filter(|slot| slot.item().is_some_and(|item| item.id().as_str() == id))
            .map(Slot::index)
            .collect()
    }

    /// Point 4: single shift-clicks into the sell menu.
    async fn shift(&self) {
        self.clean().await;
        self.give(0, "cobblestone 64").await;
        self.give(1, "dirt 16").await;
        self.give(2, "dirt 32").await;
        self.give(3, "dirt 40").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(_) = self.open("/sell", "Sell Items").await else { return };
        for (what, id, given) in [
            ("shift-click of 64 cobblestone onto empty slots", "minecraft:cobblestone", 0),
            ("shift-click of 16 dirt onto empty slots", "minecraft:dirt", 1),
            ("shift-click of 32 dirt onto a stack of 16", "minecraft:dirt", 2),
            ("shift-click of 40 dirt onto a stack of 48", "minecraft:dirt", 3),
        ] {
            let Some(screen) = self.screen().await else {
                self.say(&format!("{what}: no screen"));
                continue;
            };
            let slot = self.held_or(what, &screen, id, given);
            self.click(what, &screen, ClickKind::Shift, slot).await;
            tokio::time::sleep(Duration::from_millis(600)).await;
            if let Some(after) = self.screen().await {
                self.say(&format!("  the bot sees {:?} in the menu; the server {}", filled(after.own().take(45)), self.server_state().await));
            }
        }
        self.show_log("harness-click").await;
        self.close("the sell menu").await;
    }

    /// The same on a block's chest of 27 slots: the one size ViaBedrock opens.
    async fn chest(&self) {
        self.clean().await;
        rcon("setblock 2 -60 0 minecraft:air").await;
        rcon("setblock 2 -60 0 minecraft:chest[facing=west]{Items:[{Slot:0b,id:\"minecraft:diamond\",count:5},{Slot:4b,id:\"minecraft:dirt\",count:16}]}").await;
        rcon(&format!("tp {} 0.5 -60 0.5 -90 0", self.name)).await;
        self.give(0, "cobblestone 64").await;
        self.give(1, "dirt 32").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.act(GameAction::LookAtPosition(Position::try_new(2.5, -59.5, 0.5).unwrap())).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let asked = Instant::now();
        self.act(GameAction::Tap(Input::Mouse(MouseButton::Right))).await;
        let Some(screen) = self.opened(asked, "a right-click on a chest", "Chest").await else { return };
        println!("{}", dump(&screen));
        for (what, id, given) in [
            ("shift-click of 64 cobblestone into the chest", "minecraft:cobblestone", 0),
            ("shift-click of 32 dirt onto the chest's 16", "minecraft:dirt", 1),
        ] {
            let Some(screen) = self.screen().await else { continue };
            let slot = self.held_or(what, &screen, id, given);
            self.click(what, &screen, ClickKind::Shift, slot).await;
            tokio::time::sleep(Duration::from_millis(600)).await;
        }
        self.say(&format!("the chest on the server: {}", rcon("data get block 2 -60 0 Items").await));
        self.show_log("harness-click").await;
        self.close("the chest").await;
    }

    /// What the bot sees of its own slots with no screen open.
    async fn inventory(&self) {
        self.clean().await;
        self.give(0, "cobblestone 64").await;
        self.give(5, "diamond_sword[enchantments={\"minecraft:sharpness\":5,\"minecraft:mending\":1},custom_name={\"text\":\"Blade\",\"color\":\"red\"},lore=[\"Old line\"],damage=100]").await;
        self.give(9, "potion[potion_contents={potion:\"minecraft:strong_healing\"}]").await;
        self.give(10, "tipped_arrow[potion_contents={potion:\"minecraft:turtle_master\"}] 12").await;
        self.give(11, "enchanted_book[stored_enchantments={\"minecraft:mending\":1}]").await;
        self.give(12, "shulker_box[custom_data={shop:\"tag\"}]").await;
        self.give(28, "dirt 16").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        if let Ok(seen) = self.session.observe().await {
            for slot in seen.menu.inventory.slots() {
                if let Some(held) = slot.item() {
                    println!("    own slot {:2}: {}", slot.index(), item(held));
                }
            }
        }
        self.say(&format!("the server has {}", self.server_state().await));
    }

    /// Point 5 the other way: a chest of 27 stacks taken out with one batch. It needs no slot of
    /// the bot's to be seen.
    async fn takeout(&self) {
        self.clean().await;
        rcon("setblock 2 -60 0 minecraft:air").await;
        rcon("setblock 2 -60 0 minecraft:chest[facing=west]").await;
        for slot in 0..27 {
            rcon(&format!("item replace block 2 -60 0 container.{slot} with minecraft:cobblestone 64")).await;
        }
        rcon(&format!("tp {} 0.5 -60 0.5 -90 0", self.name)).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.act(GameAction::LookAtPosition(Position::try_new(2.5, -59.5, 0.5).unwrap())).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let asked = Instant::now();
        self.act(GameAction::Tap(Input::Mouse(MouseButton::Right))).await;
        let Some(screen) = self.opened(asked, "a right-click on a chest", "Chest").await else { return };
        match ShiftBatch::on(&screen, 0, Some(PerTick::try_from(10).unwrap())) {
            Ok(batch) => { self.send("batch of 27 out of the chest, per_tick 10", MenuAction::ShiftBatch(Box::new(batch))).await; }
            Err(refused) => self.say(&format!("batch: refused {refused:?}")),
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.say(&format!("{} of 1728 items arrived in the bot's inventory on the server", self.server_count("cobblestone").await));
        self.show_clicks().await;
        self.close("the chest").await;
    }

    /// The step's clicks as the server handled them: how many, over how long, a tick each.
    async fn show_clicks(&self) {
        let clicks = self.log("harness-click").await;
        let read = |line: &String, field: &str| -> Option<u64> { line.split_once(field)?.1.split(' ').next()?.parse().ok() };
        let mut nanos: Vec<u64> = clicks.iter().filter_map(|line| read(line, "nanos=")).collect();
        nanos.sort_unstable();
        let mut ticks: Vec<u64> = clicks.iter().filter_map(|line| read(line, "tick=")).collect();
        ticks.sort_unstable();
        let groups: Vec<usize> = ticks.chunk_by(|a, b| a == b).map(<[u64]>::len).collect();
        let span = nanos.last().zip(nanos.first()).map(|(last, first)| (last - first) as f64 / 1e6);
        let cancelled = clicks.iter().filter(|line| line.contains("cancelled=true")).count();
        self.say(&format!(
            "the server handled {} clicks ({cancelled} cancelled) in {span:?} ms, over {:?} ticks; a tick {groups:?}",
            clicks.len(), ticks.last().zip(ticks.first()).map(|(last, first)| last - first + 1)
        ));
        for line in clicks.iter().take(4) {
            println!("    {line}");
        }
    }

    /// Point 5: 36 stacks with one `shift_click_all`, `per_tick` 10.
    async fn batch(&self) {
        self.clean().await;
        for slot in 0..36 {
            self.give(slot, "cobblestone 64").await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(screen) = self.open("/sell", "Sell Items").await else { return };
        let before = self.server_count("cobblestone").await;
        let slots = Self::holding(&screen, "minecraft:cobblestone");
        self.say(&format!("batch: the server has {before} cobblestone on the bot, the bot sees {} stacks", slots.len()));
        let Some(first) = slots.first().copied() else { return };
        match ShiftBatch::on(&screen, first, Some(PerTick::try_from(10).unwrap())) {
            Ok(batch) => {
                let sent = Instant::now();
                let watch = async {
                    let (all, seen) = self.screen_where(|now| filled(now.own().take(45)).0 >= slots.len()).await;
                    let _ = seen;
                    self.say(&format!("batch: the bot sees every stack moved={all} after {:?}", sent.elapsed()));
                };
                tokio::join!(self.send("batch of 36, per_tick 10", MenuAction::ShiftBatch(Box::new(batch))), watch);
            }
            Err(refused) => self.say(&format!("batch: refused {refused:?}")),
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        let after = self.server_count("cobblestone").await;
        self.say(&format!("batch: {} of {before} items arrived in the menu on the server", before - after));
        self.show_clicks().await;
        self.close("the sell menu after the batch").await;
    }

    /// A click the plugin refuses, with nothing opened for it: the fate a script relies on.
    async fn refused(&self) {
        self.clean().await;
        let Some(house) = self.open("/ah", "Auction House").await else { return };
        for slot in [45, 46, 51] {
            self.click(&format!("click on the glass pane in slot {slot}"), &house, ClickKind::Left, slot).await;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        self.show_log("harness-click").await;
        self.close("the auction house").await;
    }

    /// Point 6: a button the plugin answers, a purchase, and a close.
    async fn button(&self) {
        self.clean().await;
        rcon("harness fill 3").await;
        let Some(house) = self.open("/ah", "Auction House").await else { return };
        let mark = self.mark();
        let asked = Instant::now();
        self.click("click on listing 0", &house, ClickKind::Left, 0).await;
        if let Some(confirm) = self.opened(asked, "that click", "Confirm Purchase").await {
            self.click("click on confirm", &confirm, ClickKind::Left, 11).await;
        }
        let bought = self.event(mark, |event| matches!(event, SessionEvent::Chat(chat) if chat.text().starts_with("You bought"))).await;
        self.say(&format!("bought: {bought:?}; {}", rcon(&format!("harness balance {}", self.name)).await));
        self.show_log("harness-click").await;
        self.close("the auction house").await;
        self.show_log("harness-close").await;
    }
}

/// `count` bots at once for `seconds`, for the translator's cost.
async fn many(connector: &AzaleaConnector, label: &str, address: &str, count: u32, seconds: u64) {
    let mut bots = Vec::new();
    for n in 1..=count {
        if let Some(bot) = connect(connector, address, &format!("AfkBot{n}"), n).await {
            bots.push(bot);
        }
    }
    println!("S2 {label} {} of {count} bots joined; holding for {seconds} s", bots.len());
    tokio::time::sleep(Duration::from_secs(seconds)).await;
    let alive = bots
        .iter()
        .filter(|(_, events)| !events.lock().unwrap().iter().any(|(_, event)| matches!(event, SessionEvent::Disconnected(_))))
        .count();
    println!("S2 {label} {alive} of {} bots still connected; {}", bots.len(), rcon("list").await);
    for (session, _) in bots {
        session.disconnect().await;
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_env("S2_LOG").unwrap_or_else(|_| "warn".into()))
        .init();
    let mut args = std::env::args().skip(1);
    let (Some(label), Some(address), Some(name)) = (args.next(), args.next(), args.next()) else {
        eprintln!("s2-bot <label> <address> <name on the server> <step>…");
        return;
    };
    assert!(address.starts_with("127.0.0.1:"), "loopback only");
    // The rig is on 127.0.0.1, which the line above holds.
    let connector = AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked);
    let steps: Vec<String> = args.collect();
    if let Some((count, seconds)) = steps.first().and_then(|step| step.strip_prefix("many:")).and_then(|rest| rest.split_once(':')) {
        many(&connector, &label, &address, count.parse().unwrap(), seconds.parse().unwrap()).await;
        return;
    }
    let Some((session, events)) = connect(&connector, &address, "AfkBot1", 1).await else {
        println!("S2 {label} the bot didn't join");
        std::process::exit(1);
    };
    let bot = Bot { label, name, session, events, logged: Default::default() };
    tokio::time::sleep(Duration::from_secs(3)).await;
    for step in &steps {
        println!("--- {step}");
        bot.logged.store(docker(&["logs", PAPER]).await.lines().count(), std::sync::atomic::Ordering::Relaxed);
        let (step, number) = step.split_once(':').unwrap_or((step, ""));
        match step {
            "identity" => bot.identity().await,
            "afk" => bot.afk(number.parse().unwrap_or(600)).await,
            "moves" => bot.moves().await,
            "chat" => bot.talk(&connector).await,
            "latency" => bot.latency(number.parse().unwrap_or(40)).await,
            "menus" => bot.menus().await,
            "shift" => bot.shift().await,
            "chest" => bot.chest().await,
            "batch" => bot.batch().await,
            "takeout" => bot.takeout().await,
            "inventory" => bot.inventory().await,
            "button" => bot.button().await,
            "refused" => bot.refused().await,
            other => println!("no step {other}"),
        }
        if !bot.alive() {
            bot.say("the session is over");
            break;
        }
    }
    bot.session.disconnect().await;
}
