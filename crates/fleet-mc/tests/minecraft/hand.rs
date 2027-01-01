//! What a server does with the hotbar slot in the bot's hand, and with what
//! the bot drops from it, on vanilla and Paper (Plan.md P18.28, P18.30;
//! ADR-0063, B3 and B4): whatever the bot does, the server does with the slot
//! it has selected itself.
//!
//! `live` holds what the live facts say of both; the `MEASURE` lines say what
//! each side said, each with the bot's game tick.

use std::time::Instant;

use fleet_core::live::LiveParts;
use fleet_core::mc::SessionHandle as _;
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::script::{Input, Key, MouseButton, Position};

use azalea::BlockPos;
use azalea::core::direction::Direction;
use azalea::protocol::packets::game::ServerboundGamePacket;
use azalea::protocol::packets::game::s_player_action::{
    Action as PlayerAction, ServerboundPlayerAction,
};

use crate::checks::ticks_pass;
use crate::harness::{Mode, Server, WITHIN, within};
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
    // A drop a plugin cancels is no use either.
    bench.rcon("harness drops cancel").await;
    a_drop_from_what_the_bot_eats(&bench, 4).await;
    bench.rcon("harness drops allow").await;

    within("disconnect", bench.session.disconnect()).await;
}

async fn all(bench: &Bench) {
    for keeps in [false, true] {
        what_the_bot_does_after_a_death(bench, keeps).await;
    }
    another_dimension(bench).await;
    a_drop_right_behind_a_selection(bench).await;
    an_attack_right_behind_a_selection(bench).await;
    a_swap_right_behind_a_selection(bench).await;
    the_start_of_mining_right_behind_a_selection(bench).await;
    a_release_right_behind_a_selection(bench).await;
    a_drop_from_what_the_bot_eats(bench, 3).await;
    a_drop_behind_a_screen(bench).await;
    where_a_server_drops_nothing(bench).await;
    a_drop_before_the_load_in_another_dimension(bench).await;
    a_server_that_never_hears_of_the_load(bench).await;
    a_drop_that_crosses_the_servers_word(bench).await;
    a_drop_in_the_tick_of_a_placed_block(bench).await;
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
    has_in_hand(bench, "minecraft:dirt", 2).await;
    has_in_hand(bench, "minecraft:cobblestone", 64).await;
    on_the_ground(bench).await;
}

/// The server puts `count` of `item` into slot 3, and the bot has read it.
async fn has_in_hand(bench: &Bench, item: &str, count: u32) {
    replace(bench, "hotbar.3", &format!("{item} {count}")).await;
    is_known_in_hand(bench, item, count).await;
}

async fn is_known_in_hand(bench: &Bench, item: &str, count: u32) {
    let stack = format!("{count} {item}");
    until(bench, &format!("{stack} in slot 3"), |known| {
        at(known, HAND).as_deref() == Some(stack.as_str())
    })
    .await;
}

/// The bot selects `slot`, and does `action` in the same go.
async fn selects_and(bench: &Bench, slot: u8, action: GameAction) {
    let slot = HotbarSlot::try_from(slot).unwrap();
    bench.perform(GameAction::SelectHotbarSlot { slot }).await;
    bench.perform(action).await;
}

/// Whether the server says so.
async fn holds_on_the_server(bench: &Bench, condition: &str) -> bool {
    let told = bench.rcon(&format!("execute if {condition}")).await;
    told.starts_with("Test passed")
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

/// The bot is back, and the server heard that its client has loaded: how long
/// that takes is up to the world's chunks.
async fn respawns(bench: &Bench) {
    let from = ticks(bench);
    is_back_from_the_dead(bench).await;
    within("the word that the bot's client has loaded", async {
        while !(talk_since(bench, from).iter()).any(|line| line.ends_with("bot: loaded")) {
            ticks_pass(&bench.session, 1).await;
        }
    })
    .await;
    ticks_pass(&bench.session, 20).await;
    on_the_ground(bench).await;
}

async fn is_back_from_the_dead(bench: &Bench) {
    assert_eq!(within("the respawn", bench.session.respawn()).await, Ok(()));
    until(bench, "a living bot with a hand", |known| {
        health(known).is_some_and(|health| health > 0.0)
            && known.place().is_some()
            && known.held().is_some()
    })
    .await;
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
    // says that its client has loaded: only from then on does the server do
    // what the bot says with what it holds.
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
    faces_a_pig(bench).await;
    bench.perform(GameAction::AttackFacingEntity).await;
    ticks_pass(&bench.session, 5).await;
    let pig = the_pigs_health(bench).await;
    bench.rcon(&format!("clear {NAME}")).await;
    bench.rcon("gamerule minecraft:keep_inventory false").await;

    eprintln!(
        "MEASURE {} after a death that keeps the inventory: {keeps}: {talk:?}; a use placed the \
         stone: {placed:?}, a drop dropped {dropped:?}, the sword left the pig {pig:?}",
        bench.name
    );
    assert!(placed.starts_with("Test passed"), "{placed}");
    assert!(dropped.contains("minecraft:stone"), "{dropped}");
    // A bare hand takes 1.
    assert_eq!(pig, "3.0f");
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

    selects_and(bench, 3, GameAction::Tap(Input::Key(Key::Drop))).await;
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

/// A pig in front of the bot, which looks at it.
async fn faces_a_pig(bench: &Bench) {
    bench.put(0.5, 0.5, 0.0).await;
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
}

/// How much the pig has left, of 10; then it's gone.
async fn the_pigs_health(bench: &Bench) -> String {
    let health = bench
        .rcon("data get entity @e[type=minecraft:pig,tag=target,limit=1] Health")
        .await;
    bench.rcon("tp @e[type=minecraft:pig] 0 -200 0").await;
    bench.rcon("kill @e[type=minecraft:pig]").await;
    on_the_ground(bench).await;
    let left = health.rsplit(' ').next().unwrap_or_default();
    left.trim().to_owned()
}

/// A sword selected and an attack in one go: the server hits with the sword,
/// which is worn. **It hits as weakly as with the empty hand before it,**
/// whoever sends it: a server takes up what the item in the hand changes, and
/// charges the next hit, only from its next tick on. So the full 7 take a
/// wait, for a sword of 13 ticks.
async fn an_attack_right_behind_a_selection(bench: &Bench) {
    replace(bench, "hotbar.0", "minecraft:air").await;
    let mut hits = Vec::new();
    for wait in [0, 15] {
        selects(bench, 0).await;
        replace(bench, "hotbar.4", "minecraft:diamond_sword").await;
        faces_a_pig(bench).await;
        let from = ticks(bench);

        if wait == 0 {
            selects_and(bench, 4, GameAction::AttackFacingEntity).await;
        } else {
            selects(bench, 4).await;
            ticks_pass(&bench.session, wait).await;
            bench.perform(GameAction::AttackFacingEntity).await;
        }
        ticks_pass(&bench.session, 5).await;

        let talk = talk_since(bench, from);
        let sword = format!("items entity {NAME} hotbar.4 minecraft:diamond_sword[damage=1]");
        let worn = holds_on_the_server(bench, &sword).await;
        let pig = the_pigs_health(bench).await;
        eprintln!(
            "MEASURE {} a sword selected and an attack {wait} ticks after it: the pig has {pig}, \
             the sword is worn: {worn}; {talk:?}",
            bench.name
        );
        hits.push((worn, pig));
    }
    let [(at_once, weak), (later, full)] = hits.try_into().unwrap();
    assert!(at_once && later);
    assert_ne!(weak, "10.0f");
    assert_eq!(full, "3.0f");
    bench.rcon(&format!("clear {NAME}")).await;
}

/// A slot selected and the hands swapped in one go: it's the selected slot's
/// item that's in the other hand.
async fn a_swap_right_behind_a_selection(bench: &Bench) {
    selects(bench, 0).await;
    replace(bench, "hotbar.0", "minecraft:dirt 5").await;
    replace(bench, "hotbar.4", "minecraft:torch 7").await;
    ticks_pass(&bench.session, 3).await;
    let from = ticks(bench);

    selects_and(bench, 4, GameAction::Tap(Input::Key(Key::SwapOffhand))).await;
    ticks_pass(&bench.session, 10).await;

    let offhand = bench
        .rcon(&format!("data get entity {NAME} equipment.offhand"))
        .await;
    eprintln!(
        "MEASURE {} slot 4 selected and a swap right behind it: {offhand:?}; {:?}",
        bench.name,
        talk_since(bench, from)
    );
    assert!(offhand.contains("minecraft:torch"), "{offhand}");
    bench.rcon(&format!("clear {NAME}")).await;
}

/// The bot holds shears, which cut leaves at once, and has selected an empty
/// hand by the time azalea starts to mine: the server breaks them with the
/// hand, so the shears aren't worn and no leaves fall.
async fn the_start_of_mining_right_behind_a_selection(bench: &Bench) {
    bench.put(0.5, 0.5, -90.0).await;
    selects(bench, 0).await;
    replace(bench, "hotbar.0", "minecraft:shears").await;
    bench
        .rcon(&format!(
            "setblock 2 {FEET} 0 minecraft:oak_leaves[persistent=true]"
        ))
        .await;
    on_the_ground(bench).await;
    let at = Position::try_new(2.5, f64::from(FEET) + 0.5, 0.5).unwrap();
    bench.perform(GameAction::LookAtPosition(at)).await;
    ticks_pass(&bench.session, 3).await;
    let from = ticks(bench);
    lock(&bench.wire).selects_before_mining = Some(4);

    let left = Input::Mouse(MouseButton::Left);
    bench.perform(GameAction::Press(left)).await;
    let gone = format!("block 2 {FEET} 0 minecraft:air");
    let deadline = Instant::now() + WITHIN;
    while !holds_on_the_server(bench, &gone).await {
        assert!(Instant::now() < deadline, "{}: no block mined", bench.name);
        ticks_pass(&bench.session, 2).await;
    }
    bench.perform(GameAction::Release(left)).await;

    let shears = format!("items entity {NAME} hotbar.0 minecraft:shears[damage=0]");
    let unworn = holds_on_the_server(bench, &shears).await;
    let fell = on_the_ground(bench).await;
    eprintln!(
        "MEASURE {} an empty hand selected right before the start of mining: the shears are \
         unworn: {unworn}, on the ground {fell:?}; {:?}",
        bench.name,
        talk_since(bench, from)
    );
    assert!(unworn);
    assert!(!fell.contains("minecraft:oak_leaves"), "{fell}");
    bench.rcon(&format!("clear {NAME}")).await;
}

/// The bot draws a bow, selects another slot and lets go in the same go: as
/// a vanilla client's, the bow isn't drawn any more, and nothing is shot.
async fn a_release_right_behind_a_selection(bench: &Bench) {
    bench
        .rcon("scoreboard objectives add shot minecraft.used:minecraft.bow")
        .await;
    bench
        .rcon(&format!("scoreboard players set {NAME} shot 0"))
        .await;
    selects(bench, 4).await;
    replace(bench, "hotbar.4", "minecraft:bow").await;
    replace(bench, "inventory.0", "minecraft:arrow 5").await;
    // At the sky.
    let look = GameAction::Look {
        yaw: 0.0,
        pitch: -90.0,
    };
    bench.perform(look).await;
    ticks_pass(&bench.session, 5).await;
    let right = Input::Mouse(MouseButton::Right);
    let mut shot = Vec::new();
    for selects_first in [true, false] {
        bench.perform(GameAction::Press(right)).await;
        // A bow at full draw takes 20 ticks.
        ticks_pass(&bench.session, 30).await;
        let from = ticks(bench);
        if selects_first {
            selects_and(bench, 3, GameAction::Release(right)).await;
        } else {
            bench.perform(GameAction::Release(right)).await;
        }
        ticks_pass(&bench.session, 10).await;
        let score = bench
            .rcon(&format!("scoreboard players get {NAME} shot"))
            .await;
        eprintln!(
            "MEASURE {} a drawn bow let go of, another slot selected right before: \
             {selects_first}: {score:?}; {:?}",
            bench.name,
            talk_since(bench, from)
        );
        shot.push(score.contains("has 1 "));
        selects(bench, 4).await;
    }
    // The second shows that the bow would have shot.
    assert_eq!(shot, [false, true]);
    bench.rcon("kill @e[type=minecraft:arrow]").await;
    bench.rcon(&format!("clear {NAME}")).await;
}

/// The bot holds the right button until one of five golden apples is eaten,
/// and drops one while it eats: the meal goes on to its end, on the server
/// too, and no other one begins. `left` are left then.
async fn a_drop_from_what_the_bot_eats(bench: &Bench, left: u32) {
    const APPLE: &str = "minecraft:golden_apple";
    bench.put(0.5, 0.5, -90.0).await;
    selects(bench, 3).await;
    has_in_hand(bench, "minecraft:dirt", 2).await;
    has_in_hand(bench, APPLE, 5).await;
    let from = ticks(bench);

    bench.perform(GameAction::HoldUntilUsed).await;
    // A meal takes 32 ticks.
    ticks_pass(&bench.session, 10).await;
    taps(bench, Key::Drop).await;
    is_known_in_hand(bench, APPLE, left).await;
    ticks_pass(&bench.session, 60).await;

    let counts = the_counts(bench).await;
    eprintln!(
        "MEASURE {} a drop while the bot eats: {counts:?}; {:?}",
        bench.name,
        talk_since(bench, from)
    );
    assert_eq!(counts, (left.to_string(), Some(format!("{left} {APPLE}"))));
    on_the_ground(bench).await;
    bench.rcon(&format!("clear {NAME}")).await;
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

/// A spectator drops nothing, nor does a dead player, and the server says
/// nothing of it. So the bot's copy doesn't change either. After a death
/// neither server drops anything before it heard that the bot's client has
/// loaded.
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

/// In another dimension a vanilla server drops before it heard that the bot's
/// client has loaded, and a Paper server doesn't, as after a death. Neither
/// says a word of it.
async fn a_drop_before_the_load_in_another_dimension(bench: &Bench) {
    let mut on_the_server = Vec::new();
    for command in [
        format!("execute in minecraft:the_nether run tp {NAME} 0.5 128 0.5"),
        format!("execute in minecraft:overworld run tp {NAME} 0.5 {FEET} 0.5 -90 0"),
    ] {
        holds_a_stack(bench).await;
        lock(&bench.wire)
            .says_at_a_respawn
            .push(dropping(PlayerAction::DropItem));
        let from = ticks(bench);
        bench.rcon(&command).await;
        ticks_pass(&bench.session, 60).await;
        let counts = the_counts(bench).await;
        eprintln!(
            "MEASURE {} a drop before the load, {command}: {counts:?}; {:?}",
            bench.name,
            talk_since(bench, from)
        );
        on_the_server.push(counts.0);
    }
    let left = if bench.name == "vanilla" { "63" } else { "64" };
    assert_eq!(on_the_server, [left, left]);
}

/// A server that never hears that the bot's client has loaded, as one a proxy
/// moves the bot to: it takes the slot the bot names all the same, and for a
/// while drops nothing. Then it waits no more. It says nothing of either, so
/// the slot isn't known after a drop until it's told again.
async fn a_server_that_never_hears_of_the_load(bench: &Bench) {
    holds_a_stack(bench).await;
    selects(bench, 4).await;
    dies(bench, true).await;
    lock(&bench.wire).keeps_the_load_to_itself = true;
    let from = ticks(bench);
    is_back_from_the_dead(bench).await;
    selects(bench, 3).await;
    let named = the_servers_held(bench).await;
    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 3).await;
    let (tick, first) = (ticks(bench) - from, the_counts(bench).await);

    let mut waited = None;
    for _ in 0..20 {
        ticks_pass(&bench.session, 10).await;
        taps(bench, Key::Drop).await;
        ticks_pass(&bench.session, 3).await;
        if the_counts(bench).await != first {
            waited = Some(ticks(bench) - from);
            break;
        }
    }
    let then = the_counts(bench).await;
    let talk = talk_since(bench, from);
    lock(&bench.wire).keeps_the_load_to_itself = false;
    eprintln!(
        "MEASURE {} a server that never hears of the load: it holds slot {named}; {tick} ticks \
         after the death a drop left {first:?}; one was done after {waited:?} ticks, and left \
         {then:?}; {talk:?}",
        bench.name
    );
    assert!(!talk.iter().any(|line| line.ends_with("bot: loaded")));
    assert_eq!(named, 3);
    assert_eq!(first, ("64".to_owned(), None));
    assert_eq!(then, ("63".to_owned(), None));

    has_in_hand(bench, "minecraft:cobblestone", 20).await;
    assert_eq!(the_counts(bench).await, stack(20));
    // The one that was dropped lies here still. The bot comes back somewhere
    // around the world's spawn, and would pick it up if that's beside it.
    on_the_ground(bench).await;
    // From the next respawn on the server hears it again.
    dies(bench, true).await;
    let from = ticks(bench);
    respawns(bench).await;
    taps(bench, Key::Drop).await;
    ticks_pass(&bench.session, 5).await;
    let dropped = the_counts(bench).await;
    ticks_pass(&bench.session, 20).await;
    let later = the_counts(bench).await;
    let talk = talk_since(bench, from);
    assert_eq!(dropped, stack(19), "a second later {later:?}; {talk:?}");
    bench.rcon("gamerule minecraft:keep_inventory false").await;
}

/// **A gap that's left:** the server changes the slot, and reads the bot's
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

/// The same with nothing crossing: the bot places a block from the stack and
/// drops from it, and a server that ticks once a second reads both in one
/// tick. What it tells then is only measured.
async fn a_drop_in_the_tick_of_a_placed_block(bench: &Bench) {
    bench.put(0.5, 0.5, -90.0).await;
    for round in 1..=3 {
        holds_a_stack(bench).await;
        bench.rcon("tick rate 1").await;
        let from = ticks(bench);
        bench.use_at(2.5, f64::from(FEET), 0.5).await;
        // The use goes out in the bot's next tick, a drop at once.
        ticks_pass(&bench.session, 2).await;
        taps(bench, Key::Drop).await;
        ticks_pass(&bench.session, 70).await;
        bench.rcon("tick rate 20").await;
        ticks_pass(&bench.session, 20).await;
        let (servers, bots) = the_counts(bench).await;
        let placed = format!("block 2 {FEET} 0 minecraft:cobblestone");
        let placed = holds_on_the_server(bench, &placed).await;
        eprintln!(
            "MEASURE {} a block placed and a drop in one server tick, {round}: placed: {placed}, \
             the server has {servers}, the bot knows {bots:?}; {:?}",
            bench.name,
            talk_since(bench, from)
        );
        bench
            .rcon(&format!("setblock 2 {FEET} 0 minecraft:air"))
            .await;
        assert!(placed);
        assert_eq!(servers, "62");
    }
    has_in_hand(bench, "minecraft:cobblestone", 20).await;
    assert_eq!(the_counts(bench).await, stack(20));
}
