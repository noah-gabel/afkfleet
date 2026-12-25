//! What a server does with the hotbar slot in the bot's hand, and with what
//! the bot drops from it, on vanilla and Paper (Plan.md P18.28, P18.30;
//! ADR-0063, B3 and B4): whatever the bot does, the server does with the slot
//! it has selected itself.
//!
//! `live` holds what the live facts say of both; the `MEASURE` lines say what
//! each side said, each with the bot's game tick.

use fleet_core::live::LiveParts;
use fleet_core::mc::SessionHandle as _;
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::{Input, Key};

use azalea::BlockPos;
use azalea::core::direction::Direction;
use azalea::protocol::packets::game::ServerboundGamePacket;
use azalea::protocol::packets::game::s_player_action::{
    Action as PlayerAction, ServerboundPlayerAction,
};

use crate::checks::ticks_pass;
use crate::harness::{Mode, Server, within};
use crate::live::{
    at, facts, health, replace, selects, slots_named_since, the_servers_held, until,
};
use crate::screens::{Bench, FEET, NAME, lock};

/// Slot 3 of the hotbar in window 0.
const HAND: u16 = 39;

#[tokio::test(flavor = "multi_thread")]
async fn slow_the_hand_on_vanilla() {
    let bench = Bench::new(Server::start(Mode::Offline).await, "vanilla").await;

    all(&bench).await;

    within("disconnect", bench.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_the_hand_on_paper() {
    let bench = Bench::new(Server::start_paper().await, "paper").await;
    bench.rcon("harness reset").await;

    the_bot_goes_back_within_a_tick(&bench).await;
    all(&bench).await;

    within("disconnect", bench.session.disconnect()).await;
}

async fn all(bench: &Bench) {
    for keeps in [false, true] {
        what_the_bot_does_after_a_death(bench, keeps).await;
    }
    another_dimension(bench).await;
    a_drop_right_behind_a_selection(bench).await;
    a_drop_behind_a_screen(bench).await;
    where_a_server_drops_nothing(bench).await;
    a_drop_that_crosses_the_servers_word(bench).await;
}

/// What both sides said since the bot's game tick `from`, each with how many
/// ticks later.
fn talk_since(bench: &Bench, from: u64) -> Vec<String> {
    (lock(&bench.wire).talk.iter())
        .filter(|(tick, _)| *tick >= from)
        .map(|(tick, line)| format!("+{}: {line}", tick - from))
        .filter(|line| !line.contains("attributes") && !line.contains("equipment"))
        .collect()
}

fn ticks(bench: &Bench) -> u64 {
    lock(&bench.wire).ticks
}

fn dropping(action: PlayerAction) -> ServerboundGamePacket {
    ServerboundGamePacket::PlayerAction(ServerboundPlayerAction {
        action,
        pos: BlockPos::default(),
        direction: Direction::Down,
        seq: 0,
    })
}

async fn taps(bench: &Bench, key: Key) {
    bench.perform(GameAction::Tap(Input::Key(key))).await;
}

/// The items on the ground, as the server has them; then they're gone.
async fn on_the_ground(bench: &Bench) -> String {
    let items = bench
        .rcon("execute as @e[type=minecraft:item] run data get entity @s Item")
        .await;
    bench.rcon("kill @e[type=minecraft:item]").await;
    items
}

/// The bot holds 64 cobblestone in slot 3, and nothing lies around.
async fn holds_a_stack(bench: &Bench) {
    selects(bench, 3).await;
    replace(bench, "hotbar.3", "minecraft:dirt 2").await;
    ticks_pass(&bench.session, 3).await;
    replace(bench, "hotbar.3", "minecraft:cobblestone 64").await;
    ticks_pass(&bench.session, 3).await;
    on_the_ground(bench).await;
}

/// How many the server has in slot 3, and what the live facts know of it.
async fn the_counts(bench: &Bench) -> (String, Option<String>) {
    let told = bench
        .rcon(&format!(
            "data get entity {NAME} Inventory[{{Slot:3b}}].count"
        ))
        .await;
    let servers = told
        .rsplit(' ')
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned();
    (servers, at(&facts(bench, LiveParts::ALL).await, HAND))
}

fn stack(count: u32) -> (String, Option<String>) {
    (
        count.to_string(),
        Some(format!("{count} minecraft:cobblestone")),
    )
}

async fn dies(bench: &Bench, keeps: bool) {
    bench
        .rcon(&format!("gamerule minecraft:keep_inventory {keeps}"))
        .await;
    bench.rcon(&format!("kill {NAME}")).await;
    until(bench, "a dead bot", |known| health(known) == Some(0.0)).await;
}

async fn respawns(bench: &Bench) {
    assert_eq!(within("the respawn", bench.session.respawn()).await, Ok(()));
    until(bench, "a living bot", |known| {
        health(known).is_some_and(|health| health > 0.0) && known.place().is_some()
    })
    .await;
    ticks_pass(&bench.session, 20).await;
    on_the_ground(bench).await;
}

/// The bot had slot 4 selected when it died. Whatever it does after the
/// respawn, the server does it with slot 4: it places the stone there and not
/// the dirt in the first one, drops of it, and hits with the sword.
async fn what_the_bot_does_after_a_death(bench: &Bench, keeps: bool) {
    selects(bench, 4).await;
    dies(bench, keeps).await;
    let from = ticks(bench);
    respawns(bench).await;
    let talk = talk_since(bench, from);
    assert_eq!(the_servers_held(bench).await, 4);
    // Paper named it. To vanilla the bot does, in the very tick in which it
    // says that its client has loaded: before that the server hears nothing
    // of what the bot does, and after it the slot is right.
    if bench.name == "vanilla" {
        let loaded = (talk.iter().position(|line| line.ends_with("bot: loaded"))).unwrap();
        let tick = talk[loaded].split(':').next().unwrap();
        let next = talk.get(loaded + 1).map(String::as_str);
        assert_eq!(next, Some(format!("{tick}: bot: holds slot 4").as_str()));
    }

    bench.put(0.5, 0.5, -90.0).await;
    replace(bench, "hotbar.0", "minecraft:dirt 5").await;
    replace(bench, "hotbar.4", "minecraft:stone 7").await;
    ticks_pass(&bench.session, 3).await;
    bench.use_at(2.5, f64::from(FEET), 0.5).await;
    ticks_pass(&bench.session, 5).await;
    let placed = bench
        .rcon(&format!("execute if block 2 {FEET} 0 minecraft:stone"))
        .await;
    bench
        .rcon(&format!("setblock 2 {FEET} 0 minecraft:air"))
        .await;
    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 5).await;
    let dropped = on_the_ground(bench).await;

    replace(bench, "hotbar.0", "minecraft:air").await;
    replace(bench, "hotbar.4", "minecraft:diamond_sword").await;
    bench
        .rcon(&format!(
            "summon minecraft:pig 0.5 {FEET} 2.5 {{NoAI:1b,Tags:[\"target\"]}}"
        ))
        .await;
    ticks_pass(&bench.session, 20).await;
    let look = GameAction::Look {
        yaw: 0.0,
        pitch: 30.0,
    };
    bench.perform(look).await;
    ticks_pass(&bench.session, 3).await;
    bench.perform(GameAction::AttackFacingEntity).await;
    ticks_pass(&bench.session, 5).await;
    let pig = bench
        .rcon("data get entity @e[type=minecraft:pig,tag=target,limit=1] Health")
        .await;
    bench.rcon("tp @e[type=minecraft:pig] 0 -200 0").await;
    bench.rcon("kill @e[type=minecraft:pig]").await;
    on_the_ground(bench).await;
    bench.rcon(&format!("clear {NAME}")).await;
    bench.rcon("gamerule minecraft:keep_inventory false").await;

    eprintln!(
        "MEASURE {} after a death that keeps the inventory: {keeps}: {talk:?}; a use placed the \
         stone: {placed:?}, a drop dropped {dropped:?}, the sword left the pig {pig:?}",
        bench.name
    );
    assert!(placed.starts_with("Test passed"), "{placed}");
    assert!(dropped.contains("minecraft:stone"), "{dropped}");
    // Of 10; a bare hand takes 1.
    assert!(pig.trim().ends_with("3.0f"), "{pig}");
}

/// Both servers name the slot in another dimension, and the bot needn't.
async fn another_dimension(bench: &Bench) {
    selects(bench, 6).await;
    for command in [
        format!("execute in minecraft:the_nether run tp {NAME} 0.5 128 0.5"),
        format!("execute in minecraft:overworld run tp {NAME} 0.5 {FEET} 0.5 -90 0"),
    ] {
        let (from, named) = (ticks(bench), lock(&bench.wire).talk.len());
        bench.rcon(&command).await;
        ticks_pass(&bench.session, 60).await;
        eprintln!(
            "MEASURE {} {command}: {:?}",
            bench.name,
            talk_since(bench, from)
        );
        assert_eq!(slots_named_since(bench, named), Vec::<u16>::new());
        assert_eq!(the_servers_held(bench).await, 6);
        let held = facts(bench, LiveParts::ALL).await.held();
        assert_eq!(held.map(HotbarSlot::get), Some(6));
    }
}

/// The server names slot 1, and in the same frame the bot goes back to slot
/// 4, the one it named last.
async fn the_bot_goes_back_within_a_tick(bench: &Bench) {
    selects(bench, 4).await;
    let (from, named) = (ticks(bench), lock(&bench.wire).talk.len());
    lock(&bench.wire).goes_back_to = Some(4);

    bench.rcon(&format!("harness hold {NAME} 1")).await;
    ticks_pass(&bench.session, 10).await;

    eprintln!(
        "MEASURE {} back to slot 4 within a tick: {:?}",
        bench.name,
        talk_since(bench, from)
    );
    assert_eq!(slots_named_since(bench, named), [4]);
    assert_eq!(the_servers_held(bench).await, 4);
    let held = facts(bench, LiveParts::ALL).await.held();
    assert_eq!(held.map(HotbarSlot::get), Some(4));
}

/// A slot selected and an item dropped from it in one go: it's the selected
/// slot's item that falls, on the server and in the bot's copy.
async fn a_drop_right_behind_a_selection(bench: &Bench) {
    selects(bench, 0).await;
    replace(bench, "hotbar.0", "minecraft:dirt 5").await;
    replace(bench, "hotbar.3", "minecraft:cobblestone 7").await;
    ticks_pass(&bench.session, 3).await;
    on_the_ground(bench).await;
    let from = ticks(bench);

    let slot = HotbarSlot::try_from(3).unwrap();
    bench.perform(GameAction::SelectHotbarSlot { slot }).await;
    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 10).await;

    let fell = on_the_ground(bench).await;
    eprintln!(
        "MEASURE {} slot 3 selected and a drop right behind it: {fell:?}; {:?}",
        bench.name,
        talk_since(bench, from)
    );
    assert!(fell.contains("minecraft:cobblestone"), "{fell}");
    assert_eq!(the_counts(bench).await, stack(6));
    assert_eq!(
        at(&facts(bench, LiveParts::ALL).await, 36).as_deref(),
        Some("5 minecraft:dirt")
    );
}

/// While a screen is open the bot's drop key does nothing, as a vanilla
/// client's. A server would drop, and say nothing of it at the screen's
/// close either.
async fn a_drop_behind_a_screen(bench: &Bench) {
    bench.put(0.5, 0.5, -90.0).await;
    bench
        .rcon(&format!("setblock 2 {FEET} 0 minecraft:chest"))
        .await;
    holds_a_stack(bench).await;
    bench.use_at(2.5, f64::from(FEET) + 0.5, 0.5).await;
    bench.screen("Chest").await;
    let from = ticks(bench);

    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 10).await;

    assert_eq!(talk_since(bench, from), Vec::<String>::new());
    assert_eq!(the_counts(bench).await, stack(64));

    lock(&bench.wire)
        .says
        .push(dropping(PlayerAction::DropItem));
    ticks_pass(&bench.session, 20).await;
    bench.close().await;
    ticks_pass(&bench.session, 20).await;
    let (servers, _) = the_counts(bench).await;
    eprintln!(
        "MEASURE {} a drop sent behind a chest all the same, then a close: the server has \
         {servers}; {:?}",
        bench.name,
        talk_since(bench, from)
    );
    assert_eq!(servers, "63");
    bench
        .rcon(&format!("setblock 2 {FEET} 0 minecraft:air"))
        .await;
}

/// A spectator drops nothing, nor does a dead player, nor one whose client
/// hasn't loaded after a respawn, and the server says nothing of it. So the
/// bot's copy doesn't change either.
async fn where_a_server_drops_nothing(bench: &Bench) {
    holds_a_stack(bench).await;
    bench.rcon(&format!("gamemode spectator {NAME}")).await;
    ticks_pass(&bench.session, 5).await;
    let from = ticks(bench);
    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 20).await;
    let spectator = the_counts(bench).await;
    let talk = talk_since(bench, from);
    eprintln!(
        "MEASURE {} a spectator's drop: {spectator:?}; {talk:?}",
        bench.name
    );
    assert_eq!(spectator, stack(64));

    // Adventure drops, as survival does.
    bench.rcon(&format!("gamemode adventure {NAME}")).await;
    ticks_pass(&bench.session, 5).await;
    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 20).await;
    assert_eq!(the_counts(bench).await, stack(63));
    bench.rcon(&format!("gamemode survival {NAME}")).await;

    bench.put(0.5, 0.5, -90.0).await;
    holds_a_stack(bench).await;
    dies(bench, true).await;
    let from = ticks(bench);
    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 20).await;
    let dead = the_counts(bench).await;
    let talk = talk_since(bench, from);
    eprintln!(
        "MEASURE {} a dead bot's drop: {dead:?}; {talk:?}",
        bench.name
    );
    assert_eq!(dead, stack(64));

    lock(&bench.wire)
        .says_at_a_respawn
        .push(dropping(PlayerAction::DropItem));
    let from = ticks(bench);
    respawns(bench).await;
    let unloaded = the_counts(bench).await;
    let talk = talk_since(bench, from);
    eprintln!(
        "MEASURE {} a drop between the respawn and the load: {unloaded:?}; {talk:?}",
        bench.name
    );
    assert_eq!(unloaded, stack(64));
    bench.rcon("gamerule minecraft:keep_inventory false").await;
}

/// **The one gap left:** the server changes the slot, and reads the bot's
/// drop before the bot read of the change. It tells the slot as it was
/// before the drop, and nothing after it, so the bot is one item off until
/// the slot is told again, as a vanilla client is. A server slowed to one
/// tick a second makes it happen.
async fn a_drop_that_crosses_the_servers_word(bench: &Bench) {
    holds_a_stack(bench).await;
    bench.rcon("tick rate 1").await;
    let from = ticks(bench);
    replace(bench, "hotbar.3", "minecraft:cobblestone 10").await;
    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 70).await;
    bench.rcon("tick rate 20").await;
    let (servers, bots) = the_counts(bench).await;
    eprintln!(
        "MEASURE {} 10 put into the hand and a drop right behind it: the server has {servers}, \
         the bot knows {bots:?}; {:?}",
        bench.name,
        talk_since(bench, from)
    );
    assert_eq!(servers, "9");

    replace(bench, "hotbar.3", "minecraft:cobblestone 20").await;
    ticks_pass(&bench.session, 5).await;
    assert_eq!(the_counts(bench).await, stack(20));
}
