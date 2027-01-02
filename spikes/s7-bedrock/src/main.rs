//! Spike S7 (Plan.md P18.39), from S2's: one bot of fleet-mc's own session code, run through the same
//! steps on a direct connection and through the Bedrock chain. Throwaway: no lints, no tests.
//!
//! `s7-bot <label> <address> <name on the server> <step>…`, the rig already up. It connects as
//! `AfkBot1`; the server calls it `AfkBot1` directly and `.AfkBot1` through Floodgate. Server-side
//! facts come from the harness's `rcon`, run in the rig's own container.
//!
//! Every wait is bounded, and a step that doesn't work is a line of the output, never an abort:
//! what doesn't work is what the spike is for.

mod crossing;
mod farm;
mod inside;
mod measure;
mod play;
mod stay;

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use azalea::app::{App, Update};
use azalea::core::tick::GameTick;
// The `Resource` derive names its crate as `bevy_ecs`.
use azalea::ecs as bevy_ecs;
use azalea::ecs::prelude::*;
use azalea::entity::LocalEntity;
use azalea::entity::inventory::Inventory;
use azalea::inventory::operations::ClickType;
use azalea::packet::game::{ReceiveGamePacketEvent, SendGamePacketEvent};
use azalea::protocol::packets::Packet as _;
use azalea::protocol::packets::game::s_client_command::{Action as ClientCommand, ServerboundClientCommand};
use azalea::protocol::packets::game::s_container_click::{HashedStack, ServerboundContainerClick};
use azalea::protocol::packets::common::s_custom_payload::ServerboundCustomPayload;
use azalea::protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket};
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
use fleet_core::script::{BlockPosition, Input, Key, MouseButton, Position};
use fleet_mc::{AzaleaConnector, McConfig, McSession};

/// The rig's server container (compose project `afkfleet-s7`): the one the bot is on, of the two
/// behind the proxy (compose.proxy.yaml).
fn paper() -> &'static str {
    if ON_SECOND.load(Relaxed) { "afkfleet-s7-second-1" } else { "afkfleet-s7-paper-1" }
}
static ON_SECOND: AtomicBool = AtomicBool::new(false);
const WITHIN: Duration = Duration::from_secs(12);

/// Where the raw output goes: not into git.
fn out() -> String {
    std::env::var("S7_OUT").unwrap_or_else(|_| "../../target/s7/out".into())
}

type Events = Arc<Mutex<Vec<(Instant, SessionEvent)>>>;

/// Clicks past fleet-mc's own gate, which lets one out only when the one before has its fate: a
/// left-click a game tick, each with its statistics request behind it, whether or not the server
/// has answered for the one before. And what came back, in order: `None` for a reply, else a
/// correction. fleet-mc knows nothing of either.
#[derive(Default)]
struct Raw {
    clicks: VecDeque<usize>,
    /// One click beside the menu, by its mouse button.
    beside: Option<u8>,
    /// The clicks a tick the translator is to be told.
    tick: Option<u8>,
    sent: Vec<Instant>,
    /// The state the server last gave each window, which every click names.
    states: std::collections::HashMap<i32, u32>,
    came: Vec<(Instant, Option<&'static str>)>,
}

#[derive(Resource, Clone, Default)]
struct RawClicks(Arc<Mutex<Raw>>);

fn send_raw(raw: Res<RawClicks>, mut me: Query<(Entity, &mut Inventory), With<LocalEntity>>, mut commands: Commands) {
    let mut raw = raw.0.lock().unwrap();
    let Ok((bot, mut inventory)) = me.single_mut() else { return };
    if inventory.id == 0 {
        raw.clicks.clear(); // the menu is gone
    }
    if let Some(clicks) = raw.tick.take() {
        let told: ServerboundGamePacket = ServerboundCustomPayload { identifier: "afkfleet:translator".into(), data: vec![1, clicks].into() }.into_variant();
        commands.trigger(SendGamePacketEvent::new(bot, told));
    }
    if let Some(button) = raw.beside.take() {
        let count = if button == 0 { inventory.carried.count() } else { 1 };
        inventory.carried.split(count as u32);
        let click = ServerboundContainerClick {
            container_id: inventory.id,
            state_id: raw.states.get(&inventory.id).copied().unwrap_or_default(),
            slot_num: -999,
            button_num: button,
            click_type: ClickType::Pickup,
            changed_slots: Default::default(),
            carried_item: HashedStack::from_item_stack(&inventory.carried),
        };
        commands.trigger(SendGamePacketEvent::new(bot, click.into_variant()));
        commands.trigger(SendGamePacketEvent::new(bot, ServerboundClientCommand { action: ClientCommand::RequestStats }.into_variant()));
        return;
    }
    let Some(slot) = raw.clicks.pop_front() else { return };
    // A whole stack onto the empty cursor, or the cursor's into an empty slot. After a click that was
    // put back both can hold one: two full stacks of a kind stay where they are.
    let there = inventory.menu().slot(slot).cloned().unwrap_or_default();
    let mut changed = Vec::new();
    if there.is_empty() != inventory.carried.is_empty() {
        let carried = std::mem::replace(&mut inventory.carried, there);
        *inventory.menu_mut().slot_mut(slot).unwrap() = carried;
        changed.push((slot as u16, HashedStack::from_item_stack(inventory.menu().slot(slot).unwrap())));
    }
    let click = ServerboundContainerClick {
        container_id: inventory.id,
        state_id: raw.states.get(&inventory.id).copied().unwrap_or_default(),
        slot_num: slot as i16,
        button_num: 0,
        click_type: ClickType::Pickup,
        changed_slots: changed.into_iter().collect(),
        carried_item: HashedStack::from_item_stack(&inventory.carried),
    };
    commands.trigger(SendGamePacketEvent::new(bot, click.into_variant()));
    commands.trigger(SendGamePacketEvent::new(bot, ServerboundClientCommand { action: ClientCommand::RequestStats }.into_variant()));
    raw.sent.push(Instant::now());
}

fn read_raw(raw: Res<RawClicks>, mut packets: MessageReader<ReceiveGamePacketEvent>) {
    for received in packets.read() {
        let mut raw = raw.0.lock().unwrap();
        let what = match &*received.packet {
            ClientboundGamePacket::AwardStats(_) => None,
            ClientboundGamePacket::ContainerSetContent(content) => { raw.states.insert(content.container_id, content.state_id); Some("content") }
            ClientboundGamePacket::ContainerSetSlot(slot) => { raw.states.insert(slot.container_id, slot.state_id); Some("slot") }
            ClientboundGamePacket::SetCursorItem(_) => Some("cursor"),
            ClientboundGamePacket::ContainerClose(_) => Some("close"),
            _ => continue,
        };
        raw.came.push((Instant::now(), what));
    }
}

struct Bot {
    raw: RawClicks,
    wire: crossing::Wire,
    flow: stay::Flow,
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

/// What the server has logged since it started.
async fn server_log() -> String {
    if inside::console().is_some() {
        return std::fs::read_to_string(inside::folder().join("server/latest.log")).unwrap_or_default();
    }
    docker(&["logs", paper()]).await
}

async fn rcon(command: &str) -> String {
    if let Some(console) = inside::console() {
        return console.run(command).await;
    }
    docker(&["exec", paper(), "rcon", command]).await
}

/// Connects account number `n` and collects its events for as long as the process runs.
async fn connect(connector: &AzaleaConnector, address: &str, account: &str, n: u32) -> Option<(McSession, Events)> {
    let params = ConnectParams {
        bot_id: format!("018bcfe5-6800-7bab-abab-{n:012x}").parse::<BotId>().unwrap(),
        server: address.parse().unwrap(),
        credentials: SessionCredentials::Offline { username: account.parse().unwrap() },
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
            // S7_CHAT: what a proxy says when it moves the bot on.
            if let (SessionEvent::Chat(chat), true) = (&event, std::env::var_os("S7_CHAT").is_some()) {
                println!("  [{who}] chat {:?}", chat.text());
            }
            // What the runtime would make of it.
            match &event {
                SessionEvent::Disconnected(reason) => println!("  [{who}] class {:?}", reason.classify()),
                SessionEvent::ConnectionFailed(failure) => {
                    println!("  [{who}] class {:?}", fleet_core::disconnect::DisconnectReason::ConnectFailed { failure: failure.clone() }.classify());
                }
                _ => {}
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

async fn until_some<F: Future<Output = bool>>(done: impl Fn() -> F) {
    let deadline = Instant::now() + WITHIN;
    while Instant::now() < deadline && !done().await {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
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
        println!("S7 {} {what}", self.label);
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
        let sent = self.session.send_chat(ChatMessage::try_from(text).unwrap(), None).await;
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
        let out = server_log().await;
        out.lines()
            .skip(self.logged.load(Relaxed))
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
        if let Some((friend, _)) = connect(connector, "127.0.0.1:25580", "Friend1", 900).await {
            let _ = friend.send_chat(ChatMessage::try_from("hi there, bot").unwrap(), None).await;
            let _ = friend.send_chat(ChatMessage::try_from(format!("/tell {} a whisper", self.name).as_str()).unwrap(), None).await;
            tokio::time::sleep(Duration::from_secs(2)).await;
            friend.disconnect().await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        for (_, event) in self.since(mark) {
            if let SessionEvent::Chat(chat) = event {
                self.say(&format!("heard kind={} sender={:?} text={:?}", chat.kind().as_str(), chat.sender().map(|sender| sender.name().to_owned()), chat.text()));
            }
        }
        let out = docker(&["logs", "--since", "15s", paper()]).await;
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
        // As they came off the network: what the server's tick makes of them is another matter.
        let mut arrived: Vec<u64> = clicks.iter().filter_map(|line| read(line, "arrived=")).collect();
        arrived.sort_unstable();
        let came: Vec<usize> = arrived.chunk_by(|a, b| b - a < 20_000_000).map(<[u64]>::len).collect();
        self.say(&format!(
            "they came in groups of {came:?}, {:?} ms from the first to the last",
            arrived.last().zip(arrived.first()).map(|(last, first)| (last - first) as f64 / 1e6)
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

    // --- S7's own menus --------------------------------------------------------------------

    async fn s7(&self, command: &str) -> String {
        rcon(&format!("s7 {command}")).await
    }

    /// Every slot of the open screen, a line each, into the output's folder, to compare the two ways.
    async fn view(&self, name: &str, screen: &Screen) {
        let mut lines = String::new();
        for slot in screen.own().chain(screen.player()) {
            let what = slot.item().map_or_else(|| "-".to_owned(), |held| {
                let full = item(held);
                full.rsplit_once(" data=").map_or(full.clone(), |(text, _)| text.to_owned())
            });
            let _ = writeln!(lines, "{} {what}", slot.index());
        }
        let path = format!("{}/view-{}-{name}.txt", out(), self.label);
        let written = std::fs::write(&path, &lines);
        // The server's own list: which slots hold how much of what.
        let server = self.s7(&format!("slots {}", self.name)).await;
        let mut seen = format!("slots={}", screen.own().count() + screen.player().count());
        for slot in screen.own().chain(screen.player()) {
            if let Some(held) = slot.item() {
                let _ = write!(seen, " {}:{}*{}", slot.index(), held.id().as_str().trim_start_matches("minecraft:"), held.count());
            }
        }
        self.say(&format!(
            "{name}: the menu has {} slots, the bot's own are {}; {} hold something; the same as the server's={} ({})",
            screen.own().count(), screen.player().count(), filled(screen.own().chain(screen.player())).0, server == seen,
            written.map_or_else(|error| error.to_string(), |()| path)
        ));
        if server != seen {
            println!("    server {server}\n    bot    {seen}");
        }
    }

    async fn stock_some(&self) {
        self.give(0, "cobblestone 64").await;
        self.give(5, "diamond_sword[enchantments={\"minecraft:sharpness\":5},custom_name={\"text\":\"Blade\",\"color\":\"red\"},lore=[\"Old line\"]]").await;
        self.give(9, "potion[potion_contents={potion:\"minecraft:strong_healing\"}]").await;
        self.give(28, "dirt 16").await;
        self.give(35, "lime_stained_glass_pane 3").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }

    /// Points 1 and 2: a menu of four or six rows, slot by slot, and clicks on the last slots.
    async fn rows(&self, kind: &str, title: &str, clicks: &[u16]) {
        self.clean().await;
        self.stock_some().await;
        let Some(screen) = self.open(&format!("/menu {kind}"), title).await else { return };
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.view(kind, &screen).await;
        for &slot in clicks {
            let Some(screen) = self.screen().await else { continue };
            self.click(&format!("click on slot {slot}"), &screen, ClickKind::Left, slot).await;
        }
        self.show_log("harness-click").await;
        if let Some(screen) = self.screen().await {
            self.view(&format!("{kind}-after"), &screen).await;
        }
        self.close("that menu").await;
    }

    /// Point 1's menu as it's meant: three stacks go in with shift-clicks, then Confirm.
    async fn sell(&self) {
        self.clean().await;
        self.give(0, "cobblestone 64").await;
        self.give(1, "dirt 16").await;
        self.give(28, "cobblestone 5").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(screen) = self.open("/menu sell4", "Sell Items").await else { return };
        match ShiftBatch::on(&screen, screen.kind().own_slots(), Some(PerTick::try_from(10).unwrap())) {
            Ok(batch) => { self.send("the cobblestone goes in", MenuAction::ShiftBatch(Box::new(batch))).await; }
            Err(refused) => self.say(&format!("batch: refused {refused:?}")),
        }
        if let Some(screen) = self.screen().await {
            self.click("Confirm in slot 35", &screen, ClickKind::Left, 35).await;
        } else {
            self.say("Confirm: the menu is gone before it can be clicked");
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        self.show_log("s7-sold").await;
        self.show_clicks().await;
        self.say(&format!("on the server: {}", self.s7(&format!("count {} COBBLESTONE", self.name)).await));
        self.close("that menu").await;
        self.say(&format!("after it: {}", self.s7(&format!("count {} COBBLESTONE", self.name)).await));
    }

    /// The menu that keeps its items until the button (S7.md, "Slot to slot"): each stack from the
    /// bot's slot into the menu's, the button, the sale, the close. `stacks/way[/what]`:
    /// - `27` in one opening, or `36`, the other 9 in a second one;
    /// - `wait`: two left-clicks a stack, each when the one before has its fate, and a game tick
    ///   after it at the soonest, as a script's clicks go; `flow`: a click a tick, without waiting;
    ///   `shift` and a number: one `shift_click_all` with so many a tick;
    /// - `back<n>`: the server puts click number `n` back; `slow<n>`: it takes 400 ms for it.
    async fn fill(&self, how: &str) {
        let mut parts = how.split('/');
        let stacks: usize = parts.next().and_then(|n| n.parse().ok()).unwrap_or(27);
        let way = parts.next().unwrap_or("wait");
        self.clean().await;
        self.s7(&format!("stock {} COBBLESTONE", self.name)).await;
        for slot in stacks..36 {
            // From the hotbar down: the bot's own slots 9 to 35 are the menu's first ones.
            rcon(&format!("item replace entity {} hotbar.{} with minecraft:air", self.name, slot - 27)).await;
        }
        for what in parts {
            if let Some(n) = what.strip_prefix("back") {
                self.s7(&format!("cancel {n}")).await;
            } else if let Some(n) = what.strip_prefix("slow") {
                self.s7(&format!("slow {n} 400")).await;
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        let started = Instant::now();
        let mut told = String::new();
        for (opening, count) in [27, stacks.saturating_sub(27)].into_iter().enumerate().filter(|(_, count)| *count > 0) {
            let asked = Instant::now();
            self.chat("/menu sell4").await;
            let left = if opening == 0 { stacks } else { count };
            let (ready, screen) = self.screen_where(|screen| screen.title().as_str() == "Sell Items" && filled(screen.player()).0 == left).await;
            let Some(screen) = screen.filter(|_| ready) else { self.say(&format!("fill {how}: the menu didn't come")); return };
            let opened = asked.elapsed();
            let from = Self::holding(&screen, "minecraft:cobblestone");
            let clicks: Vec<usize> = from.iter().take(count).enumerate().flat_map(|(to, from)| [usize::from(*from), to]).collect();
            let filling = Instant::now();
            let fates = match way {
                "wait" => self.two_clicks(&clicks).await,
                "flow" => self.flow(clicks).await,
                _ => {
                    let per_tick = way.trim_start_matches("shift").parse().unwrap_or(1i64);
                    self.fate(MenuAction::ShiftBatch(Box::new(ShiftBatch::on(&screen, from[0], Some(PerTick::try_from(per_tick).unwrap())).unwrap()))).await
                }
            };
            let filled_in = filling.elapsed();
            let held = self.s7(&format!("count {} COBBLESTONE", self.name)).await;
            let pressing = Instant::now();
            let button = match self.screen().await {
                Some(screen) => self.fate(MenuAction::Click(Click::on(&screen, ClickKind::Left, 35).unwrap())).await,
                None => "no menu is left".to_owned(),
            };
            let pressed = pressing.elapsed();
            let closing = Instant::now();
            if let Some(screen) = self.screen().await {
                let _ = self.session.menu(MenuCommand::Close(screen.id())).await;
            }
            let _ = write!(told, "\n    opening {}: open {opened:.2?}, fill {filled_in:.2?} ({fates}), the server then {held}; button {pressed:.2?} ({button})", opening + 1);
            if stacks == 27 || opening == 1 {
                self.chat("/balance").await; // the session holds it back until the close is done
            }
            let _ = write!(told, ", close {:.2?}", closing.elapsed());
        }
        let whole = started.elapsed() ;
        tokio::time::sleep(Duration::from_millis(700)).await;
        let sold: Vec<String> = self.log("s7-sold").await.iter().filter_map(|line| Some(line.split_once("count=")?.1.split(' ').next()?.to_owned())).collect();
        self.say(&format!(
            "fill {how}: whole {whole:.2?}; sold {sold:?}; at the end {}; {} clicks on the server{told}",
            self.s7(&format!("count {} COBBLESTONE", self.name)).await, self.log("harness-click").await.len()
        ));
        self.show_clicks().await;
        // What the server read, in its order: c a click, q the plugin's question behind it.
        let order: String = server_log().await.lines().skip(self.logged.load(Relaxed))
            .filter(|line| line.contains(&format!("player={} ", self.name)))
            .filter_map(|line| if line.contains("harness-click") { Some('c') } else if line.contains("s7-asked") { Some('q') } else { None }).collect();
        self.say(&format!("fill {how}: the server read {order}"));
    }

    /// Sends `action` and gives its fate's name.
    async fn fate(&self, action: MenuAction) -> String {
        let mark = self.mark();
        if let Err(refused) = self.session.menu(MenuCommand::Act(action)).await {
            return format!("not sent: {refused:?}");
        }
        match self.event(mark, |event| matches!(event, SessionEvent::Clicked(_))).await {
            Some((_, SessionEvent::Clicked(result))) => result.fate.to_string(),
            _ => "no fate".to_owned(),
        }
    }

    /// Left-clicks one after the other: each waits for the fate before it, and a game tick at least.
    async fn two_clicks(&self, clicks: &[usize]) -> String {
        let (mut fates, mut took) = (Vec::new(), Vec::new());
        for slot in clicks {
            let Some(screen) = self.screen().await else { fates.push("no menu is left".to_owned()); break };
            let Ok(click) = Click::on(&screen, ClickKind::Left, *slot as u16) else { fates.push("no such slot".to_owned()); break };
            let sent = Instant::now();
            fates.push(self.fate(MenuAction::Click(click)).await);
            took.push(sent.elapsed());
            tokio::time::sleep(Duration::from_millis(50).saturating_sub(sent.elapsed())).await;
        }
        took.sort();
        format!("{}, a fate in {:.0?}, the slowest {:.0?}", runs(&fates), took.get(took.len() / 2).copied().unwrap_or_default(), took.last().copied().unwrap_or_default())
    }

    /// The same clicks, one a game tick, with no wait for any answer.
    async fn flow(&self, clicks: Vec<usize>) -> String {
        let count = clicks.len();
        {
            let mut raw = self.raw.0.lock().unwrap();
            *raw = Raw { clicks: clicks.into(), states: std::mem::take(&mut raw.states), ..Raw::default() };
        }
        let replies = |raw: &Raw| raw.came.iter().filter(|(_, what)| what.is_none()).count();
        until(Duration::from_secs(20), || { let raw = self.raw.0.lock().unwrap(); raw.clicks.is_empty() && replies(&raw) >= raw.sent.len() }).await;
        let raw = self.raw.0.lock().unwrap();
        let (mut fates, mut took, mut corrected) = (Vec::new(), Vec::new(), false);
        for (at, what) in &raw.came {
            if what.is_some() {
                corrected = true;
            } else {
                took.extend(raw.sent.get(fates.len()).map(|sent| *at - *sent));
                fates.push(if corrected { "rejected".to_owned() } else { "ok".to_owned() });
                corrected = false;
            }
        }
        if fates.iter().any(|fate| fate != "ok") {
            let came: Vec<_> = raw.came.iter().map(|(_, what)| what.unwrap_or("REPLY")).collect();
            println!("    what came: {}", came.join(" "));
        }
        took.sort();
        format!("{} of {count} sent, {} replies: {}, a fate in {:.0?}, the slowest {:.0?}", raw.sent.len(), fates.len(), runs(&fates),
            took.get(took.len() / 2).copied().unwrap_or_default(), took.last().copied().unwrap_or_default())
    }

    /// A proxy's move to the other server: `/server`, with what the bot reads of it and whether its
    /// first clicks there are answered. `what[/distance][/flip]`:
    /// - `none`: no menu is open; `open`: one is; `click`: a click is on its way, on a server that
    ///   takes 1.5 s for it;
    /// - a number: how far the other server lets a player see;
    /// - `flip`: two clicks before it, so that the plugin's next question is the other one.
    async fn moving(&self, how: &str) {
        let parts: Vec<&str> = how.split('/').collect();
        let what = parts[0];
        let place = format!("tp {} 0.5 -60 0.5 0 0", self.name);
        self.s7("delay 0").await;
        self.clean().await;
        self.stock_some().await;
        rcon("setblock 2 -60 2 minecraft:gold_block").await;
        rcon(&place).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        if parts.contains(&"flip") {
            if self.open("/menu six", "Menu six").await.is_some() {
                for slot in [3, 4] {
                    let Some(screen) = self.screen().await else { break };
                    self.click("a click before the move", &screen, ClickKind::Left, slot).await;
                }
            }
            self.close("that menu").await;
        }
        let onto = if ON_SECOND.load(Relaxed) { "lobby" } else { "second" };
        // How far the other server lets a player see, before the bot comes.
        ON_SECOND.fetch_xor(true, Relaxed);
        if let Some(distance) = parts.iter().find_map(|part| part.parse::<u32>().ok()) {
            self.s7(&format!("distance {distance}")).await;
        }
        ON_SECOND.fetch_xor(true, Relaxed);
        if what != "none" {
            let Some(screen) = self.open("/menu six", "Menu six").await else { return };
            if what == "click" {
                self.s7("delay 1500").await;
                let click = Click::on(&screen, ClickKind::Left, 5).unwrap();
                self.say(&format!("a click on a slow server: {:?}", self.session.menu(MenuCommand::Act(MenuAction::Click(click))).await));
            }
        }
        // Velocity takes a command each 50 ms, and hands a quicker one on to the server.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let (mark, wire, asked) = (self.mark(), self.wire.len(), Instant::now());
        self.chat(&format!("/server {onto}")).await;
        if what == "click" {
            tokio::time::sleep(Duration::from_secs(3)).await;
            self.s7("delay 0").await;
        }
        // From here on the rig asks the other server.
        ON_SECOND.fetch_xor(true, Relaxed);
        self.logged.store(server_log().await.lines().count(), Relaxed);
        until_some(|| async { rcon("list").await.contains(&self.name) }).await;
        self.say(&format!("move {how} to {onto}: there after {:?}: {}", asked.elapsed(), rcon("list").await));
        tokio::time::sleep(Duration::from_secs(3)).await;
        for (at, event) in self.since(mark) {
            match event {
                SessionEvent::Chat(chat) => println!("    {:?} after the command: chat {:?}", at - asked, chat.text()),
                SessionEvent::MenuUpdated(_) => {}
                other => println!("    {:?} after the command: {other:?}", at - asked),
            }
        }
        self.say(&format!("move {how}: on the wire: {}", self.wire.words(wire).join(", ")));
        let see = || async {
            let Ok(seen) = self.session.observe().await else { return "nothing".to_owned() };
            let bot = seen.facts.bot();
            let held: Vec<String> = seen.menu.inventory.slots().filter_map(|slot| Some(format!("{}:{}*{}", slot.index(), slot.item()?.id().as_str().trim_start_matches("minecraft:"), slot.item()?.count()))).collect();
            format!(
                "at {:.1} {:.1} {:.1} in {}, a menu open={}, the marker {:?}, the ground {:?}, health {}, own {held:?}", bot.position.x(), bot.position.y(), bot.position.z(), bot.dimension.as_str(),
                seen.menu.screen.is_some(), seen.facts.blocks().get(BlockPosition { x: 2, y: -60, z: 2 }).map(|id| id.as_str().to_owned()),
                seen.facts.blocks().get(BlockPosition { x: 0, y: -61, z: 0 }).map(|id| id.as_str().to_owned()), bot.health
            )
        };
        self.say(&format!("move {how}: the bot sees {}", see().await));
        self.say(&format!("move {how}: the server has {} {}", self.server_state().await, rcon(&format!("data get entity {} Pos", self.name)).await));
        // Where they disagree about the place, does a walk put it right?
        self.act(GameAction::Press(Input::Key(Key::Left))).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.act(GameAction::Release(Input::Key(Key::Left))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let bot = self.session.observe().await.map(|seen| seen.facts.bot().position);
        self.say(&format!("move {how}, half a second's walk from there: the bot is at {bot:?}; the server {}", rcon(&format!("data get entity {} Pos", self.name)).await));
        rcon(&place).await;
        rcon("setblock 2 -60 2 minecraft:diamond_block").await;
        self.clean().await;
        self.stock_some().await;
        self.say(&format!("move {how}, given its things there: the bot sees {}", see().await));
        self.act(GameAction::Press(Input::Key(Key::Forward))).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.act(GameAction::Release(Input::Key(Key::Forward))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.say(&format!("move {how}, half a second's walk: the bot sees {}; the server {}", see().await, rcon(&format!("data get entity {} Pos", self.name)).await));
        for round in 1..=3 {
            if let Some(screen) = self.open("/menu six", "Menu six").await {
                self.click(&format!("move {how}: click {round} there"), &screen, ClickKind::Left, 7).await;
            }
            if let Some(screen) = self.screen().await {
                let _ = self.session.menu(MenuCommand::Close(screen.id())).await;
            }
            tokio::time::sleep(Duration::from_millis(1500)).await;
        }
        self.fill("27/shift10").await;
        self.s7("delay 0").await;
    }

    /// Plan.md P18.36, only measured: another slot selected and `/ah sell` right behind it. Which
    /// item does the server offer? `rounds` times each way round. `rounds/ms` waits in between, to
    /// tell the chain's part in it from the bot's.
    async fn hand(&self, how: &str) {
        let (rounds, wait) = how.split_once('/').unwrap_or((how, "0"));
        let rounds: usize = rounds.parse().unwrap_or(20);
        let wait = Duration::from_millis(wait.parse().unwrap_or(0));
        self.clean().await;
        self.give(27, "diamond 1").await;
        self.give(28, "emerald 1").await;
        let select = |slot: u8| GameAction::SelectHotbarSlot { slot: fleet_core::mode::HotbarSlot::try_from(slot).unwrap() };
        self.act(select(0)).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let mut tally = std::collections::BTreeMap::new();
        for _ in 0..rounds {
            for (slot, want) in [(1, "emerald"), (0, "diamond")] {
                self.act(select(slot)).await;
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
                self.chat("/ah sell 5").await;
                let (ready, screen) = self.screen_where(|screen| screen.title().as_str() == "Confirm Listing" && filled(screen.own()).0 > 0).await;
                let offered = screen.filter(|_| ready).map_or("nothing", |screen| {
                    let has = |id: &str| screen.own().filter_map(Slot::item).any(|item| item.id().as_str().ends_with(id));
                    if has("emerald") { "emerald" } else if has("diamond") { "diamond" } else { "something else" }
                });
                *tally.entry(format!("selected {want}: offered {offered}")).or_insert(0) += 1;
                if let Some(screen) = self.screen().await {
                    let _ = self.session.menu(MenuCommand::Close(screen.id())).await;
                }
                tokio::time::sleep(Duration::from_millis(1100)).await;
            }
        }
        self.say(&format!("another slot and /ah sell {wait:?} behind it: {tally:?}"));
    }

    /// How long a click's fate takes: `rounds` cancelled clicks in one menu, one after the other.
    async fn times(&self, rounds: usize) {
        self.clean().await;
        let Some(first) = self.open("/menu six", "Menu six").await else { return };
        let (mut took, mut fates) = (Vec::new(), std::collections::BTreeMap::new());
        for round in 0..rounds {
            let screen = self.screen().await.unwrap_or_else(|| first.clone());
            let Ok(click) = Click::on(&screen, ClickKind::Left, (round % 54) as u16) else { continue };
            let mark = self.mark();
            let sent = Instant::now();
            if let Err(refused) = self.session.menu(MenuCommand::Act(MenuAction::Click(click))).await {
                *fates.entry(format!("not sent: {refused:?}")).or_insert(0) += 1;
                break;
            }
            if let Some((at, SessionEvent::Clicked(result))) = self.event(mark, |event| matches!(event, SessionEvent::Clicked(_))).await {
                took.push(at - sent);
                *fates.entry(result.fate.to_string()).or_insert(0) += 1;
            }
            // Not in step with the server's ticks.
            tokio::time::sleep(Duration::from_millis(60 + (round as u64 * 37) % 50)).await;
        }
        took.sort();
        let pick = |share: usize| took.get(took.len().saturating_sub(1) * share / 100);
        self.say(&format!("{} clicks: {fates:?}; median {:?}, 90% {:?}, worst {:?}", took.len(), pick(50), pick(90), pick(100)));
        self.close("that menu").await;
    }

    /// Point 3: 36 stacks into a menu whose plugin cancels every click and moves the items itself.
    /// `kind/n/ms`: click number `n` takes the server `ms`; with 0 for `n`, each one does.
    async fn quick(&self, what: &str) {
        let mut parts = what.split('/');
        let kind = parts.next().unwrap_or_default();
        let slow = parts.next().zip(parts.next());
        self.clean().await;
        self.s7(&format!("stock {} COBBLESTONE", self.name)).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(screen) = self.open(&format!("/menu {kind}"), "Quick Sell").await else { return };
        let count = || async { self.s7(&format!("count {} COBBLESTONE", self.name)).await };
        self.say(&format!("{kind}: the bot sees {:?} of its own; the server: {}", filled(screen.player()), count().await));
        match slow {
            Some(("0", ms)) => { self.s7(&format!("delay {ms}")).await; }
            Some((n, ms)) => { self.s7(&format!("slow {n} {ms}")).await; }
            None => {}
        }
        let sent = Instant::now();
        match ShiftBatch::on(&screen, screen.kind().own_slots(), Some(PerTick::try_from(10).unwrap())) {
            Ok(batch) => { self.send(&format!("{kind}: batch of 36, per_tick 10"), MenuAction::ShiftBatch(Box::new(batch))).await; }
            Err(refused) => self.say(&format!("batch: refused {refused:?}")),
        }
        // Whether they all get there, and when: 36 moves in the server's log.
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut moved = self.log("s7-moved").await;
        while moved.len() < 36 && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(100)).await;
            moved = self.log("s7-moved").await;
        }
        self.s7("delay 0").await;
        tokio::time::sleep(Duration::from_millis(1500)).await;
        moved = self.log("s7-moved").await;
        let into = moved.iter().filter(|line| line.contains(" in to=")).count();
        self.say(&format!(
            "{kind}: {into} stacks in, {} back out, {} clicks on nothing, {:?} after the batch; the server: {}",
            moved.len() - into, self.log("s7-nothing").await.len(), sent.elapsed(), count().await
        ));
        self.show_clicks().await;
        if kind == "swaps" {
            self.show_log("s7-late").await; // clicks meant for the first menu that landed in the second
        }
        if let Some(screen) = self.screen().await {
            self.view(&format!("{kind}-after"), &screen).await;
            self.click("Confirm in slot 49", &screen, ClickKind::Left, 49).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            self.show_log("s7-sold").await;
        } else {
            self.say(&format!("{kind}: no screen is left"));
        }
        self.close("that menu").await;
        self.say(&format!("{kind}, at the end: {}", count().await));
    }

    /// Point 4: five menus one after the other, and one the server closes.
    /// The windows that are no chest: does one open for the bot, and stay open on the server?
    async fn windows(&self) {
        for kind in ["anvil", "crafting", "smithing", "stonecutter", "hopper", "dispenser", "furnace"] {
            self.clean().await;
            let mark = self.mark();
            self.chat(&format!("/menu {kind}")).await;
            let seen = self.event(mark, |event| matches!(event, SessionEvent::MenuOpened(..))).await.is_some();
            tokio::time::sleep(Duration::from_millis(500)).await;
            let shown = self.screen().await.map(|screen| screen.kind().as_str().to_owned());
            let state = rcon(&format!("harness state {}", self.name)).await;
            let server = state.split("screen=").nth(1).and_then(|rest| rest.split(' ').next()).unwrap_or("?").to_owned();
            self.say(&format!("{kind}: opened for the bot={seen}, it shows {shown:?}; the server has {server}"));
            self.close(kind).await;
        }
    }

    async fn five(&self) {
        self.clean().await;
        for (kind, title) in [("rows1", "Menu rows1"), ("rows3", "Menu rows3"), ("sell4", "Sell Items"), ("rows5", "Menu rows5"), ("six", "Menu six")] {
            if let Some(screen) = self.open(&format!("/menu {kind}"), title).await {
                self.say(&format!("{kind}: {} slots of its own", screen.own().count()));
            }
            self.close(kind).await;
        }
        let mark = self.mark();
        if self.open("/menu closes", "Menu closes").await.is_some() {
            let closed = self.event(mark, |event| matches!(event, SessionEvent::MenuClosed(_))).await;
            self.say(&format!("the server closes it: seen={}, open on the bot={}", closed.is_some(), self.screen().await.is_some()));
        }
        if self.open("/menu rows2", "Menu rows2").await.is_some() {
            self.close("the one after it").await;
        }
        self.show_log("harness-open").await;
        self.show_log("harness-close").await;
    }

    /// A menu the server opens again, with the same title, at each click.
    async fn again(&self) {
        self.clean().await;
        let Some(screen) = self.open("/menu again", "Menu again").await else { return };
        self.click("a click that opens it again", &screen, ClickKind::Left, 2).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        let now = self.screen().await;
        self.say(&format!("then: {:?} (first {:?})", now.as_ref().map(Screen::id), screen.id()));
        if let Some(screen) = now {
            self.click("and once more", &screen, ClickKind::Left, 4).await;
        }
        self.show_log("harness-click").await;
        self.close("it").await;
    }

    /// Point 5: a click on a server that stands still for `delay` ms inside it.
    async fn slow(&self, delay: u64) {
        self.clean().await;
        self.give(0, "cobblestone 64").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        for (kind, title, what, slot) in [("six", "Menu six", "a cancelled click", 20), ("sell4", "Sell Items", "a click the menu lets through", 36)] {
            let Some(screen) = self.open(&format!("/menu {kind}"), title).await else { continue };
            self.s7(&format!("delay {delay}")).await;
            self.click(&format!("{what}, {delay} ms slow"), &screen, ClickKind::Left, slot).await;
            self.s7("delay 0").await;
            tokio::time::sleep(Duration::from_millis(500)).await;
            self.close("it").await;
        }
        self.show_log("harness-click").await;
    }

    /// When the bot is told that its close is done, on a server that takes `delay` ms for one. The
    /// session holds a chat line back until then, for a second at most (ADR-0036, 2026-12-26).
    async fn closing(&self, delay: u64) {
        self.clean().await;
        for round in 1..=5 {
            let Some(screen) = self.open("/menu rows3", "Menu rows3").await else { continue };
            tokio::time::sleep(Duration::from_millis(300)).await;
            self.s7(&format!("delay {delay}")).await;
            let from = self.log("harness-close").await.len();
            let closed = Instant::now();
            let given = self.session.menu(MenuCommand::Close(screen.id())).await;
            self.chat("/balance").await;
            let told = closed.elapsed();
            until_some(|| async { self.log("harness-close").await.len() > from }).await;
            self.s7("delay 0").await;
            self.say(&format!("close {round} {given:?}: the bot hears that it's done after {told:?}; the server took {delay} ms for it alone"));
            tokio::time::sleep(Duration::from_millis(1100)).await;
        }
    }

    /// The case of ADR-0036's amendment of 2026-12-20: a close while the server stands still for
    /// `stall` ms, and a command right behind it, which opens the next menu. Whose screen does the
    /// bot take for open in the end, and whose has the server?
    async fn behind(&self, stall: u64) {
        self.clean().await;
        let (mut wrong, mut none) = (0, 0);
        for round in 1..=20 {
            let Some(screen) = self.open("/menu rows3", "Menu rows3").await else { continue };
            if stall > 0 {
                self.s7(&format!("stall {stall}")).await;
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            let closed = Instant::now();
            let _ = self.session.menu(MenuCommand::Close(screen.id())).await;
            self.chat("/menu rows2").await;
            let sent = closed.elapsed();
            tokio::time::sleep(Duration::from_millis(stall + 1500)).await;
            let bot = self.screen().await.map(|screen| screen.title().as_str().to_owned());
            let state = self.server_state().await;
            let server = state.contains("Menu rows2");
            wrong += usize::from(bot.is_some() != server);
            none += usize::from(bot.is_none());
            println!("    {round}: the command went out {sent:?} behind the close; the bot has {bot:?} open, the server {}", if server { "it too" } else { "none" });
            if let Some(open) = self.screen().await {
                let _ = self.session.menu(MenuCommand::Close(open.id())).await;
            }
            tokio::time::sleep(Duration::from_millis(800)).await;
        }
        self.say(&format!("a command right behind a close, {stall} ms stall: {wrong} of 20 times the bot took a screen for open that the server had closed, or the other way round; {none} times it had none"));
    }

    /// A menu whose plugin sends the whole inventory again at each click on it: does a click behind
    /// it hear its answer before the server has read it? The second click takes the server 400 ms.
    async fn resend(&self, kind: &str) {
        let title = format!("Menu {kind}");
        for (what, slot) in [("a cancelled click", 4), ("an accepted click", 27)] {
            for round in 1..=5 {
                self.clean().await;
                self.give(0, "cobblestone 64").await;
                tokio::time::sleep(Duration::from_millis(700)).await;
                if self.screen().await.is_none_or(|screen| screen.title().as_str() != title) {
                    self.open(&format!("/menu {kind}"), &title).await;
                    tokio::time::sleep(Duration::from_millis(300)).await;
                }
                self.s7("slow 2 400").await;
                for (which, slot) in [("first, a cancelled one", 2), (what, slot)] {
                    let Some(screen) = self.screen().await else { continue };
                    self.click(&format!("{kind} {round}: {which}"), &screen, ClickKind::Left, slot).await;
                    if let Some(now) = self.screen().await {
                        println!("    the bot holds {:?} and sees {:?} in that slot", now.cursor().map(item), now.slot(slot).and_then(Slot::item).map(item));
                    }
                }
                tokio::time::sleep(Duration::from_millis(700)).await;
                // The stack goes back to where it was.
                if let Some(screen) = self.screen().await.filter(|screen| screen.cursor().is_some()) {
                    self.click("back", &screen, ClickKind::Left, 27).await;
                }
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        }
        self.show_log("harness-click").await;
        self.close("it").await;
    }

    /// Point 5: clicks that Bedrock has no request for, or that Geyser would make another one of.
    async fn cannot(&self) {
        self.clean().await;
        self.stock_some().await;
        for (what, kind, slot) in [
            ("a right-click on a single item", ClickKind::Right, 0),
            ("a right-click on nine items", ClickKind::Right, 8),
            ("a left-click on an empty slot", ClickKind::Left, 55),
            ("Q on nine items", ClickKind::Drop, 8),
            ("Ctrl+Q on nine items", ClickKind::DropStack, 8),
            ("number key 1 on nine items", ClickKind::NumberKey(fleet_core::mode::HotbarSlot::try_from(0u8).unwrap()), 8),
        ] {
            let Some(screen) = self.open("/menu six", "Menu six").await else { continue };
            self.click(what, &screen, kind, slot).await;
            self.close("it").await;
        }
        self.show_log("harness-click").await;
    }

    /// Point 8: links this Bedrock account to the Java player `Human1`, with Floodgate's command.
    async fn link(&self, connector: &AzaleaConnector) {
        let Some((human, heard)) = connect(connector, "127.0.0.1:25580", "Human1", 800).await else { return };
        tokio::time::sleep(Duration::from_secs(1)).await;
        let _ = human.send_chat(ChatMessage::try_from("/linkaccount AfkBot1").unwrap(), None).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        let lines = |events: &Events| -> Vec<String> {
            events.lock().unwrap().iter().filter_map(|(_, event)| match event {
                SessionEvent::Chat(chat) => Some(chat.text().to_owned()),
                _ => None,
            }).collect()
        };
        let told = lines(&heard);
        self.say(&format!("the Java player hears {told:?}"));
        // The code is the last word made of digits alone.
        let code = told.iter().rev().flat_map(|line| line.split(|c: char| !c.is_ascii_digit())).find(|word| word.len() >= 4).map(str::to_owned);
        if let Some(code) = code {
            self.chat(&format!("/linkaccount Human1 {code}")).await;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
        self.say(&format!("the Bedrock player hears {:?}; connected={}", lines(&self.events), self.alive()));
        human.disconnect().await;
    }

    /// Point 6: a death and the way back, with the bot's own inventory after it.
    async fn respawn(&self) {
        self.clean().await;
        rcon("gamerule keep_inventory true").await;
        self.stock_some().await;
        let mark = self.mark();
        let killed = Instant::now();
        self.say(&rcon(&format!("kill {}", self.name)).await);
        // What the bot's actor does two seconds after a death.
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.say(&format!("respawn: {:?}", self.session.respawn().await));
        tokio::time::sleep(Duration::from_secs(6)).await;
        for (at, event) in self.since(mark) {
            if !matches!(event, SessionEvent::Chat(_) | SessionEvent::MenuUpdated(_)) {
                self.say(&format!("{:?} after the kill: {event:?}", at - killed));
            }
        }
        self.show_log("s7-respawn").await;
        self.say(&format!("the server has {} {}", self.server_state().await, rcon(&format!("data get entity {} Health", self.name)).await));
        if let Ok(seen) = self.session.observe().await {
            self.say(&format!("the bot is alive={} at {:?} with {} stacks", self.alive(), seen.facts.bot().position, seen.menu.inventory.slots().filter(|slot| slot.item().is_some()).count()));
        }
        // It is really back when it can act.
        self.act(GameAction::Press(Input::Key(Key::Forward))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.act(GameAction::Release(Input::Key(Key::Forward))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.say(&format!("after a second's walk: bot {:?}, server {}", self.at().await, rcon(&format!("data get entity {} Pos", self.name)).await));
        self.rows("six", "Menu six", &[53]).await;
    }
}

/// `ok`, `ok`, `rejected` as `2 ok, 1 rejected`, in their order.
fn runs(fates: &[String]) -> String {
    fates.chunk_by(|a, b| a == b).map(|run| format!("{} {}", run.len(), run[0])).collect::<Vec<_>>().join(", ")
}

/// `count` bots at once for `seconds`, for the translator's cost.
async fn many(connector: &AzaleaConnector, label: &str, address: &str, count: u32, seconds: u64) {
    let mut bots = Vec::new();
    for n in 1..=count {
        if let Some(bot) = connect(connector, address, &format!("AfkBot{n}"), n).await {
            bots.push(bot);
        }
    }
    println!("S7 {label} {} of {count} bots joined; holding for {seconds} s", bots.len());
    tokio::time::sleep(Duration::from_secs(seconds)).await;
    let alive = bots
        .iter()
        .filter(|(_, events)| !events.lock().unwrap().iter().any(|(_, event)| matches!(event, SessionEvent::Disconnected(_))))
        .count();
    println!("S7 {label} {alive} of {} bots still connected; {}", bots.len(), rcon("list").await);
    for (session, _) in bots {
        session.disconnect().await;
    }
}

/// The translator's CPU time in seconds, its memory now and its peak, in MiB, from its cgroup, and
/// the MiB it was sent, by the bots and the server together.
async fn cost() -> (f64, f64, f64, f64) {
    let read = docker(&["exec", "afkfleet-s7-translator-1", "sh", "-c",
        "head -1 /sys/fs/cgroup/cpu.stat; cat /sys/fs/cgroup/memory.current /sys/fs/cgroup/memory.peak; awk '{sum += $1} END {printf \"%d\", sum}' /sys/class/net/eth*/statistics/rx_bytes"]).await;
    let mut numbers = read.split_whitespace().filter_map(|word| word.parse::<f64>().ok());
    let mut next = || numbers.next().unwrap_or(f64::NAN);
    (next() / 1e6, next() / 1_048_576.0, next() / 1_048_576.0, next() / 1_048_576.0)
}

/// Point 10: `count` bots for `seconds`, each with the menu that cancels its clicks open and one
/// batch of 36 stacks after the other going in; then as long with the menus closed.
async fn load(connector: &AzaleaConnector, label: &str, address: &str, prefix: &str, count: u32, seconds: u64) {
    let mut bots = Vec::new();
    for n in 1..=count {
        let account = format!("AfkBot{n}");
        if let Some((session, events)) = connect(connector, address, &account, n).await {
            bots.push(Arc::new(Bot { label: format!("{label}-{n}"), name: format!("{prefix}{account}"), session, events, logged: Default::default(), raw: RawClicks::default(), wire: Default::default(), flow: Default::default() }));
        }
    }
    println!("S7 {label} {} of {count} bots joined", bots.len());
    tokio::time::sleep(Duration::from_secs(10)).await;
    let before = cost().await;
    tokio::time::sleep(Duration::from_secs(seconds)).await;
    let idle = cost().await;
    println!("S7 {label} idle: {:.1} % of a core, {:.0} MiB; {:.1} KiB/s came in", (idle.0 - before.0) / seconds as f64 * 100.0, idle.1, (idle.3 - before.3) * 1024.0 / seconds as f64);
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut runs = tokio::task::JoinSet::new();
    for bot in bots.iter().map(Arc::clone) {
        runs.spawn(async move {
            let mut took: Vec<(Duration, String)> = Vec::new();
            while Instant::now() < until && bot.alive() {
                rcon(&format!("s7 stock {} COBBLESTONE", bot.name)).await;
                bot.chat("/menu cancel").await;
                let (ready, screen) = bot.screen_where(|screen| filled(screen.player()).0 == 36).await;
                let Some(screen) = screen.filter(|_| ready) else { took.push((WITHIN, "no screen".into())); continue };
                let mark = bot.mark();
                let sent = Instant::now();
                let batch = ShiftBatch::on(&screen, screen.kind().own_slots(), Some(PerTick::try_from(10).unwrap())).unwrap();
                let given = bot.session.menu(MenuCommand::Act(MenuAction::ShiftBatch(Box::new(batch)))).await;
                match bot.event(mark, |event| matches!(event, SessionEvent::Clicked(_))).await {
                    Some((at, SessionEvent::Clicked(result))) => {
                        tokio::time::sleep(Duration::from_millis(200)).await;
                        let left = rcon(&format!("s7 count {} COBBLESTONE", bot.name)).await;
                        took.push((at - sent, format!("{} {left}", result.fate)));
                    }
                    _ => took.push((WITHIN, format!("no fate, {given:?}"))),
                }
                let _ = bot.session.menu(MenuCommand::Close(screen.id())).await;
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            took
        });
    }
    let mut all = Vec::new();
    while let Some(done) = runs.join_next().await {
        all.extend(done.unwrap());
    }
    let after = cost().await;
    let spent = seconds as f64 + (Instant::now() - until).as_secs_f64();
    let mut times: Vec<Duration> = all.iter().map(|(time, _)| *time).collect();
    times.sort();
    let mut fates = std::collections::BTreeMap::new();
    for (_, fate) in &all {
        *fates.entry(fate.clone()).or_insert(0) += 1;
    }
    println!(
        "S7 {label} {count} bots, menus open: {} batches in {spent:.0} s, median {:?}, worst {:?}; {:.1} % of a core, {:.0} MiB, peak {:.0} MiB; {:.1} KiB/s came in",
        all.len(), times.get(times.len() / 2), times.last(), (after.0 - idle.0) / spent * 100.0, after.1, after.2, (after.3 - idle.3) * 1024.0 / spent
    );
    for (fate, times) in fates {
        println!("    {times} x {fate}");
    }
    println!("S7 {label} {} of {count} bots still on", bots.iter().filter(|bot| bot.alive()).count());
    for bot in bots {
        bot.session.disconnect().await;
    }
}

/// A whole standalone agent on `config`, script engine and all, until it's stopped (hands.sh).
async fn agent(config: &str) {
    use fleet_agent::heartbeat::FileHeartbeat;
    use fleet_agent::run::{RunParts, run};
    let config = fleet_agent::config::load(std::path::Path::new(config)).expect("a config");
    rustls::crypto::aws_lc_rs::default_provider().install_default().expect("one provider");
    let connector = AzaleaConnector::new(&config.mc).with_targets(TargetPolicy::Unchecked);
    let heartbeat = FileHeartbeat::new(config.heartbeat_file.clone());
    let parts = RunParts {
        config,
        connector: Arc::new(connector.clone()),
        diagnostics: connector,
        signals: fleet_agent::signals::OsSignals::install().expect("signals"),
        heartbeat,
        anchor: chrono::Utc::now(),
        seed: 7,
        managed: None,
        metrics: None,
    };
    println!("the agent ended: {:?}", Box::pin(run(parts)).await);
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_env("S7_LOG").unwrap_or_else(|_| "warn".into()))
        .init();
    let mut args = std::env::args().skip(1);
    if std::env::args().nth(1).as_deref() == Some("agent") {
        agent(std::env::args().nth(2).as_deref().unwrap_or_default()).await;
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("measure") {
        return measure::measure(std::env::args().nth(2).and_then(|n| n.parse().ok()).unwrap_or(10));
    }
    let (Some(label), Some(address), Some(name)) = (args.next(), args.next(), args.next()) else {
        eprintln!("s7-bot <label> <address> <name on the server> <step>…");
        return;
    };
    // The rig is on 127.0.0.1; inside its own network (compose.stay.yaml), which leads nowhere else, it's a name.
    let address = match address.as_str() {
        "translator:25568" | "paper:25565" => tokio::net::lookup_host(&address).await.unwrap().next().unwrap().to_string(),
        _ => address,
    };
    assert!(address.starts_with("127.0.0.1:") || inside::console().is_some(), "loopback only");
    let raw = RawClicks::default();
    let for_app = raw.clone();
    let wire = crossing::Wire::default();
    let wires = wire.clone();
    let flow = stay::Flow::default();
    let flows = flow.clone();
    let connector = AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked).with_app_hook(move |_, app: &mut App| {
        app.insert_resource(for_app.clone()).add_systems(GameTick, send_raw).add_systems(Update, read_raw);
        crossing::watches(app, &wires);
        stay::watches(app, &flows);
    });
    let steps: Vec<String> = args.collect();
    if let Some((count, seconds)) = steps.first().and_then(|step| step.strip_prefix("many:")).and_then(|rest| rest.split_once(':')) {
        many(&connector, &label, &address, count.parse().unwrap(), seconds.parse().unwrap()).await;
        return;
    }
    if let Some((count, seconds)) = steps.first().and_then(|step| step.strip_prefix("load:")).and_then(|rest| rest.split_once(':')) {
        let prefix = if name.starts_with('.') { "." } else { "" };
        load(&connector, &label, &address, prefix, count.parse().unwrap(), seconds.parse().unwrap()).await;
        return;
    }
    let Some((session, events)) = connect(&connector, &address, &std::env::var("S7_ACCOUNT").unwrap_or_else(|_| "AfkBot1".into()), 1).await else {
        println!("S7 {label} the bot didn't join");
        std::process::exit(1);
    };
    let bot = Bot { label, name, session, events, logged: Default::default(), raw, wire, flow };
    tokio::time::sleep(Duration::from_secs(3)).await;
    for step in &steps {
        println!("--- {step}");
        bot.logged.store(server_log().await.lines().count(), Relaxed);
        let (step, number) = step.split_once(':').unwrap_or((step, ""));
        match step {
            "identity" => bot.identity().await,
            "afk" => bot.afk(number.parse().unwrap_or(600)).await,
            "cost" => { let now = cost().await; bot.say(&format!("the translator has {:.0} MiB, {:.0} at its most, after {:.0} s of CPU", now.1, now.2, now.0)); }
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
            "sell4" => bot.rows("sell4", "Sell Items", &[35, 27]).await,
            "six" => bot.rows("six", "Menu six", &[53, 20, 0]).await,
            "sell" => bot.sell().await,
            "quick" => bot.quick(number).await,
            "fill" => bot.fill(number).await,
            "move" => bot.moving(number).await,
            "cross" => bot.crossing(number).await,
            "hand" => bot.hand(number).await,
            "five" => bot.five().await,
            "windows" => bot.windows().await,
            "times" => bot.times(number.parse().unwrap_or(100)).await,
            "again" => bot.again().await,
            "slow" => bot.slow(number.parse().unwrap_or(1500)).await,
            "closing" => bot.closing(number.parse().unwrap_or(700)).await,
            "behind" => bot.behind(number.parse().unwrap_or(0)).await,
            "resend" => bot.resend(number).await,
            "cannot" => bot.cannot().await,
            "respawn" => bot.respawn().await,
            "link" => bot.link(&connector).await,
            "stay" => bot.stay(number).await,
            "drops" => bot.drops().await,
            "silent" => bot.silent(number).await,
            "cart" => bot.cart(&connector, &address).await,
            "press" => bot.press(number).await,
            "second" => bot.second(number.parse().unwrap_or(5)).await,
            "tick" => bot.tick(number.parse().unwrap()).await,
            "noise" => bot.noise(number).await,
            "transfer" => bot.transfer(number).await,
            other => println!("no step {other}"),
        }
        if !bot.alive() {
            bot.say("the session is over");
            break;
        }
    }
    bot.session.disconnect().await;
}
