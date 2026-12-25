//! The hotbar slot in the bot's hand and what it drops from it, on real
//! servers (Plan.md P18.28, P18.30; ADR-0063, B3 and B4).
//!
//! The `MEASURE` lines say what each server was told, what it did and what
//! it said of it, each with the bot's game tick.

use fleet_core::live::LiveParts;
use fleet_core::mc::SessionHandle as _;
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::{Input, Key};

use azalea::BlockPos;
use azalea::core::direction::Direction;
use azalea::protocol::packets::game::s_player_action::{
    Action as PlayerAction, ServerboundPlayerAction,
};
use azalea::protocol::packets::game::{ServerboundGamePacket, ServerboundSetCarriedItem};

use crate::checks::ticks_pass;
use crate::harness::{Mode, Server, within};
use crate::live::{at, facts, health, replace, selects, the_servers_held, until};
use crate::screens::{Bench, FEET, NAME, lock};

#[tokio::test(flavor = "multi_thread")]
async fn slow_the_hand_on_vanilla() {
    let bench = Bench::new(Server::start(Mode::Offline).await, "vanilla").await;
    all(&bench, false).await;
    within("disconnect", bench.session.disconnect()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn slow_the_hand_on_paper() {
    let bench = Bench::new(Server::start_paper().await, "paper").await;
    bench.rcon("harness reset").await;
    all(&bench, true).await;
    within("disconnect", bench.session.disconnect()).await;
}

async fn all(bench: &Bench, paper: bool) {
    bench.rcon("gamerule minecraft:advance_time false").await;
    for keeps in [false, true] {
        for says in [false, true] {
            a_death(bench, keeps, says).await;
        }
        named_at_the_respawn(bench, keeps).await;
    }
    another_dimension(bench).await;
    drops(bench, "").await;
    if paper {
        bench.rcon("harness drops cancel").await;
        drops(bench, "CANCELLED ").await;
        bench.rcon("harness drops allow").await;
        goes_back_within_a_tick(bench).await;
    }
    a_drop_behind_a_chest(bench).await;
    a_drop_in_the_tick_of_a_selection(bench).await;
    a_drop_as_a_spectator(bench).await;
    a_drop_in_the_servers_tick_of_a_change(bench).await;
    a_drop_while_dead(bench).await;
    a_drop_at_the_respawn(bench).await;
    if paper {
        for line in bench.server.log().await.lines() {
            if line.contains("harness-held") || line.contains("harness-drop") {
                eprintln!("LOG paper {line}");
            }
        }
    }
}

fn ticks(bench: &Bench) -> u64 {
    lock(&bench.wire).ticks
}

/// What both sides said since the bot's game tick `from`, each with how many
/// ticks later.
fn talk_since(bench: &Bench, from: u64) -> Vec<String> {
    (lock(&bench.wire).talk.iter())
        .filter(|(tick, _)| *tick >= from)
        .map(|(tick, line)| format!("+{}: {line}", tick - from))
        .collect()
}

fn holds(slot: u16) -> ServerboundGamePacket {
    ServerboundGamePacket::SetCarriedItem(ServerboundSetCarriedItem { slot })
}

fn dropping(action: PlayerAction) -> ServerboundGamePacket {
    ServerboundGamePacket::PlayerAction(ServerboundPlayerAction {
        action,
        pos: BlockPos::default(),
        direction: Direction::Down,
        seq: 0,
    })
}

async fn kill(bench: &Bench, keeps: bool) {
    bench
        .rcon(&format!("gamerule minecraft:keep_inventory {keeps}"))
        .await;
    bench.rcon("kill @e[type=minecraft:item]").await;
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
}

/// The items on the ground: what `data get` says of each.
async fn on_the_ground(bench: &Bench) -> String {
    bench
        .rcon("execute as @e[type=minecraft:item] run data get entity @s Item")
        .await
}

async fn in_hand(bench: &Bench) -> String {
    let hand = bench
        .rcon(&format!("data get entity {NAME} SelectedItem"))
        .await;
    let held = the_servers_held(bench).await;
    format!("slot {held}, {hand:?}")
}

async fn a_death(bench: &Bench, keeps: bool, says: bool) {
    selects(bench, 6).await;
    selects(bench, 4).await;
    kill(bench, keeps).await;
    let from = ticks(bench);
    respawns(bench).await;
    let servers = the_servers_held(bench).await;
    eprintln!(
        "MEASURE {} death keeps={keeps}: the server holds {servers}, the bot reads {}, facts {:?}; {:#?}",
        bench.name,
        bench.observe().await.facts.bot().selected.get(),
        facts(bench, LiveParts::ALL).await.held(),
        talk_since(bench, from)
    );
    if says {
        let from = ticks(bench);
        lock(&bench.wire).says.push(holds(4));
        ticks_pass(&bench.session, 20).await;
        eprintln!(
            "MEASURE {} death keeps={keeps}: named slot 4 again: the server holds {}, facts {:?}; {:?}",
            bench.name,
            the_servers_held(bench).await,
            facts(bench, LiveParts::ALL).await.held(),
            talk_since(bench, from)
        );
    }

    // What the bot's next actions use.
    bench.put(0.5, 0.5, -90.0).await;
    replace(bench, "hotbar.0", "minecraft:dirt 5").await;
    replace(bench, "hotbar.4", "minecraft:stone 7").await;
    ticks_pass(&bench.session, 3).await;
    let ground = f64::from(FEET);
    bench.use_at(2.5, ground, 0.5).await;
    ticks_pass(&bench.session, 5).await;
    let mut placed = "neither";
    for block in ["dirt", "stone"] {
        let test = bench
            .rcon(&format!("execute if block 2 {FEET} 0 minecraft:{block}"))
            .await;
        if test.starts_with("Test passed") {
            placed = block;
        }
    }
    bench
        .rcon(&format!("setblock 2 {FEET} 0 minecraft:air"))
        .await;
    bench.perform(GameAction::Tap(Input::Key(Key::Drop))).await;
    ticks_pass(&bench.session, 5).await;
    let dropped = on_the_ground(bench).await;
    bench.rcon("kill @e[type=minecraft:item]").await;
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
    eprintln!(
        "MEASURE {} death keeps={keeps} named={says}: dirt in slot 0 and stone in 4: a use placed {placed}, \
         a drop dropped {dropped:?}; a sword in 4 and nothing in 0: the pig {pig:?}",
        bench.name
    );
    bench.rcon("tp @e[type=minecraft:pig] 0 -200 0").await;
    bench.rcon("kill @e[type=minecraft:pig]").await;
    bench.rcon("kill @e[type=minecraft:item]").await;
    bench.rcon(&format!("clear {NAME}")).await;
}

/// The bot names its slot in the respawn's own frame: before its client has
/// loaded, and before it read whether the server names one.
async fn named_at_the_respawn(bench: &Bench, keeps: bool) {
    selects(bench, 6).await;
    selects(bench, 4).await;
    kill(bench, keeps).await;
    lock(&bench.wire).says_at_a_respawn.push(holds(4));
    let from = ticks(bench);
    respawns(bench).await;
    eprintln!(
        "MEASURE {} death keeps={keeps}, named slot 4 at the respawn: the server holds {}, the bot reads {}, facts {:?}; {:?}",
        bench.name,
        the_servers_held(bench).await,
        bench.observe().await.facts.bot().selected.get(),
        facts(bench, LiveParts::ALL).await.held(),
        talk_since(bench, from)
    );
}

async fn another_dimension(bench: &Bench) {
    selects(bench, 6).await;
    for (what, command) in [
        (
            "into the nether",
            format!("execute in minecraft:the_nether run tp {NAME} 0.5 128 0.5"),
        ),
        (
            "back",
            format!("execute in minecraft:overworld run tp {NAME} 0.5 {FEET} 0.5 -90 0"),
        ),
    ] {
        let from = ticks(bench);
        bench.rcon(&command).await;
        ticks_pass(&bench.session, 60).await;
        eprintln!(
            "MEASURE {} {what}: the server holds {}, facts {:?}; {:?}",
            bench.name,
            the_servers_held(bench).await,
            facts(bench, LiveParts::ALL).await.held(),
            talk_since(bench, from)
        );
    }
}

async fn hands(bench: &Bench, item: &str) {
    replace(bench, "weapon.mainhand", item).await;
    ticks_pass(&bench.session, 3).await;
    bench.rcon("kill @e[type=minecraft:item]").await;
}

async fn drops(bench: &Bench, what: &str) {
    // The bot looks a little up: what it throws lands out of its reach.
    selects(bench, 3).await;
    bench
        .perform(GameAction::Look {
            yaw: 0.0,
            pitch: -30.0,
        })
        .await;
    for (item, key) in [
        ("minecraft:cobblestone 64", Key::Drop),
        ("minecraft:cobblestone 64", Key::DropStack),
        ("minecraft:cobblestone 1", Key::Drop),
        ("minecraft:cobblestone 1", Key::DropStack),
        ("minecraft:air", Key::Drop),
        ("minecraft:air", Key::DropStack),
    ] {
        hands(bench, item).await;
        let from = ticks(bench);
        bench.perform(GameAction::Tap(Input::Key(key))).await;
        ticks_pass(&bench.session, 30).await;
        eprintln!(
            "MEASURE {} {what}drop {key:?} of {item}: the server {}, on the ground {:?}, the bot {:?}; {:?}",
            bench.name,
            in_hand(bench).await,
            on_the_ground(bench).await,
            at(&facts(bench, LiveParts::ALL).await, 39),
            talk_since(bench, from)
        );
    }
    bench.rcon("kill @e[type=minecraft:item]").await;
}

async fn goes_back_within_a_tick(bench: &Bench) {
    selects(bench, 4).await;
    let from = ticks(bench);
    bench.rcon(&format!("harness hold {NAME} 1")).await;
    ticks_pass(&bench.session, 10).await;
    eprintln!(
        "MEASURE {} the server names slot 1: the server holds {}, the bot reads {}; {:?}",
        bench.name,
        the_servers_held(bench).await,
        bench.observe().await.facts.bot().selected.get(),
        talk_since(bench, from)
    );
}

async fn a_drop_behind_a_chest(bench: &Bench) {
    bench.put(0.5, 0.5, -90.0).await;
    bench
        .rcon(&format!("setblock 2 {FEET} 0 minecraft:chest"))
        .await;
    selects(bench, 3).await;
    hands(bench, "minecraft:cobblestone 64").await;
    bench.use_at(2.5, f64::from(FEET) + 0.5, 0.5).await;
    bench.screen("Chest").await;
    for action in [PlayerAction::DropItem, PlayerAction::DropAllItems] {
        let from = ticks(bench);
        bench.perform(GameAction::Tap(Input::Key(Key::Drop))).await;
        ticks_pass(&bench.session, 5).await;
        let held_back = talk_since(bench, from);
        lock(&bench.wire).says.push(dropping(action));
        ticks_pass(&bench.session, 30).await;
        eprintln!(
            "MEASURE {} {action:?} behind a chest (the key alone: {held_back:?}): the server {}, the bot {:?}; {:?}",
            bench.name,
            in_hand(bench).await,
            at(&facts(bench, LiveParts::ALL).await, 39),
            talk_since(bench, from)
        );
    }
    let from = ticks(bench);
    bench.close().await;
    ticks_pass(&bench.session, 20).await;
    eprintln!(
        "MEASURE {} after the chest's close: {:?}",
        bench.name,
        talk_since(bench, from)
    );
    bench
        .rcon(&format!("setblock 2 {FEET} 0 minecraft:air"))
        .await;
}

async fn a_drop_in_the_tick_of_a_selection(bench: &Bench) {
    for round in 0..3 {
        selects(bench, 0).await;
        replace(bench, "hotbar.0", "minecraft:dirt 5").await;
        replace(bench, "hotbar.4", "minecraft:stone 7").await;
        ticks_pass(&bench.session, 3).await;
        bench.rcon("kill @e[type=minecraft:item]").await;
        let from = ticks(bench);
        let slot = HotbarSlot::try_from(4).unwrap();
        bench.perform(GameAction::SelectHotbarSlot { slot }).await;
        bench.perform(GameAction::Tap(Input::Key(Key::Drop))).await;
        ticks_pass(&bench.session, 10).await;
        eprintln!(
            "MEASURE {} round {round}: slot 4 selected and a drop right behind it: on the ground {:?}; {:?}",
            bench.name,
            on_the_ground(bench).await,
            talk_since(bench, from)
        );
    }
    bench.rcon(&format!("clear {NAME}")).await;
}

async fn a_drop_as_a_spectator(bench: &Bench) {
    selects(bench, 3).await;
    hands(bench, "minecraft:cobblestone 64").await;
    for mode in ["spectator", "adventure", "creative"] {
        bench.rcon(&format!("gamemode {mode} {NAME}")).await;
        ticks_pass(&bench.session, 5).await;
        let from = ticks(bench);
        bench.perform(GameAction::Tap(Input::Key(Key::Drop))).await;
        ticks_pass(&bench.session, 30).await;
        eprintln!(
            "MEASURE {} a drop in {mode}: the server {}, on the ground {:?}; {:?}",
            bench.name,
            in_hand(bench).await,
            on_the_ground(bench).await,
            talk_since(bench, from)
        );
    }
    bench.rcon(&format!("gamemode survival {NAME}")).await;
    bench.put(0.5, 0.5, -90.0).await;
}

/// The server, slowed to one tick a second, changes the slot and reads the
/// drop before it tells either.
async fn a_drop_in_the_servers_tick_of_a_change(bench: &Bench) {
    selects(bench, 3).await;
    hands(bench, "minecraft:cobblestone 64").await;
    bench.rcon("tick rate 1").await;
    for round in 0..4 {
        let from = ticks(bench);
        replace(bench, "weapon.mainhand", "minecraft:cobblestone 10").await;
        bench.perform(GameAction::Tap(Input::Key(Key::Drop))).await;
        ticks_pass(&bench.session, 70).await;
        eprintln!(
            "MEASURE {} round {round}: 10 put in the hand and a drop right behind it: the server {}, the bot {:?}; {:?}",
            bench.name,
            in_hand(bench).await,
            at(&facts(bench, LiveParts::ALL).await, 39),
            talk_since(bench, from)
        );
    }
    bench.rcon("tick rate 20").await;
}

async fn a_drop_while_dead(bench: &Bench) {
    selects(bench, 3).await;
    hands(bench, "minecraft:cobblestone 64").await;
    kill(bench, true).await;
    let from = ticks(bench);
    bench.perform(GameAction::Tap(Input::Key(Key::Drop))).await;
    ticks_pass(&bench.session, 20).await;
    eprintln!(
        "MEASURE {} a drop while dead: the server {}, on the ground {:?}, the bot {:?}; {:?}",
        bench.name,
        in_hand(bench).await,
        on_the_ground(bench).await,
        at(&facts(bench, LiveParts::ALL).await, 39),
        talk_since(bench, from)
    );
    respawns(bench).await;
    eprintln!(
        "MEASURE {} and after the respawn: the server {}; {:?}",
        bench.name,
        in_hand(bench).await,
        talk_since(bench, from)
    );
}

async fn a_drop_at_the_respawn(bench: &Bench) {
    selects(bench, 6).await;
    selects(bench, 3).await;
    hands(bench, "minecraft:cobblestone 64").await;
    kill(bench, true).await;
    lock(&bench.wire)
        .says_at_a_respawn
        .push(dropping(PlayerAction::DropItem));
    let from = ticks(bench);
    respawns(bench).await;
    eprintln!(
        "MEASURE {} a drop between the respawn and the load: the server {}, on the ground {:?}, the bot {:?}; {:?}",
        bench.name,
        in_hand(bench).await,
        on_the_ground(bench).await,
        at(&facts(bench, LiveParts::ALL).await, 39),
        talk_since(bench, from)
    );
}
