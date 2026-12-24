//! The brief's four steps, run against the Paper harness with the stand-in as the client.

use std::sync::Arc;
use std::time::{Duration, Instant};

use azalea::Client;
use azalea::block::BlockState;
use azalea::client_inventory::{CloseContainerEvent, ContainerClickEvent};
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::position::{BlockPos, Vec3};
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::Health;
use azalea::entity::{EntityUuid, HasClientLoaded, LookDirection, Position};
use azalea::inventory::operations::{ClickOperation, PickupClick, QuickMoveClick};
use azalea::local_player::WorldHolder;
use azalea::world::WorldName;
use azalea::physics::client_movement::WalkDirection;
use azalea::registry::item::ItemStack;
use tokio::time::sleep;

use crate::hub::{Gate, Hub, Way};
use crate::standin::{StandIn, Teleports};
use crate::{BOT, bot, rcon, way_a};

pub struct Report {
    failed: Vec<String>,
}

impl Report {
    fn check(&mut self, what: &str, good: bool, seen: impl std::fmt::Display) {
        println!("  {} {what}: {seen}", if good { "PASS" } else { "FAIL" });
        if !good {
            self.failed.push(what.to_owned());
        }
    }
}

async fn wait(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let until = Instant::now() + limit;
    while Instant::now() < until {
        if done() {
            return true;
        }
        sleep(Duration::from_millis(20)).await;
    }
    done()
}

const S5: Duration = Duration::from_secs(5);

fn loaded(client: &Client) -> bool {
    client.component::<HasClientLoaded>().is_ok()
}

pub fn position(client: &Client) -> Vec3 {
    **client.component::<Position>().unwrap()
}

fn near(a: Vec3, b: [f64; 3], within: f64) -> bool {
    a.distance_to(Vec3::new(b[0], b[1], b[2])) <= within
}

fn open_menu(client: &Client) -> Option<(i32, Vec<ItemStack>)> {
    let inventory = client.component::<Inventory>().unwrap();
    inventory.container_menu.as_ref().map(|menu| (inventory.id, menu.slots().into()))
}

fn own_slots(client: &Client) -> Vec<ItemStack> {
    client.component::<Inventory>().unwrap().inventory_menu.slots().into()
}

fn show(items: &[ItemStack]) -> String {
    items.iter().enumerate().filter(|(_, item)| !item.is_empty())
        .map(|(slot, item)| format!("{slot}:{:?}x{}", item.kind(), item.count()))
        .collect::<Vec<_>>().join(" ")
}

fn click(client: &Client, window_id: i32, operation: ClickOperation) {
    let entity = client.entity;
    client.ecs.write().trigger(ContainerClickEvent { entity, window_id, operation });
}

fn close(client: &Client, id: i32) {
    let entity = client.entity;
    client.ecs.write().trigger(CloseContainerEvent { entity, id });
}

fn block(client: &Client, pos: BlockPos) -> Option<BlockState> {
    client.component::<WorldHolder>().unwrap().shared.read().get_block_state(pos)
}

/// Every block the bot holds, against the stand-in's: how many are the same, how many differ,
/// how many chunks the stand-in lacks.
/// A world that lives changes between two looks, and the two clients hear of it a frame apart.
/// So what differs is looked at again: a real difference stays.
async fn settled_chunks(bot: &Client, other: &Client) -> (usize, usize, usize, usize) {
    for _ in 0..3 {
        let found = compare_chunks(bot, other);
        if found.1 == 0 && found.3 == 0 {
            return found;
        }
        println!("  {} missing and {} different, looked at again in half a second", found.1, found.3);
        sleep(Duration::from_millis(500)).await;
    }
    compare_chunks(bot, other)
}

fn compare_chunks(bot: &Client, other: &Client) -> (usize, usize, usize, usize) {
    let (mut chunks, mut missing, mut same, mut different) = (0, 0, 0, 0);
    let ours = bot.component::<WorldHolder>().unwrap().clone();
    let theirs = other.component::<WorldHolder>().unwrap().clone();
    let partial = ours.partial.read();
    for (pos, chunk) in way_a::held_chunks(&partial.chunks) {
        chunks += 1;
        let Some(other) = theirs.shared.read().chunks.get(&pos) else {
            missing += 1;
            continue;
        };
        let (chunk, other) = (chunk.read(), other.read());
        for (a, b) in chunk.sections.iter().zip(other.sections.iter()) {
            for i in 0..4096 {
                if a.states.get_at_index(i) == b.states.get_at_index(i) {
                    same += 1;
                } else {
                    different += 1;
                    if different <= 5 {
                        println!("  a block differs in chunk {pos:?}, at {i} of its section: the bot has {:?}, the client {:?}",
                            a.states.get_at_index(i), b.states.get_at_index(i));
                    }
                }
            }
        }
    }
    (chunks, missing, same, different)
}

fn entities(client: &Client) -> usize {
    let mut ecs = client.ecs.write();
    ecs.query::<(&MinecraftEntityId, &EntityUuid)>().iter(&ecs).count()
}

fn teleports(hub: &Hub) -> u32 {
    hub.with(|h| h.tally.server_sent.get("player_position").copied().unwrap_or(0))
}

/// Fills the holes earlier runs dug and takes away what they built: the world outlives a run.
async fn level() {
    for command in [
        "fill -40 -61 -40 40 -61 40 minecraft:grass_block".to_owned(),
        "fill -40 -60 -40 40 -57 40 minecraft:air".to_owned(),
        "fill -40 -56 -40 40 -53 40 minecraft:air".to_owned(),
        "kill @e[type=!player]".to_owned(),
        format!("tp {BOT} 0.5 -60 0.5"),
    ] {
        println!("  rcon> {command}\n        {}", rcon::run(&command));
    }
    sleep(Duration::from_secs(1)).await;
}

/// Things in the world a rebuilt join may lose.
fn furnish(at: [f64; 3]) {
    let (x, y, z) = (at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32);
    for command in [
        format!("setblock {} {y} {z} minecraft:oak_sign{{front_text:{{messages:[\"S1\",\"takeover\",\"\",\"\"]}}}}", x - 3),
        format!("setblock {} {y} {} minecraft:chest", x - 3, z + 1),
        format!("setblock {} {y} {} minecraft:torch", x - 3, z + 2),
        format!("summon minecraft:armor_stand {} {y} {} {{CustomName:\"Stand\",CustomNameVisible:1b}}", x - 4, z),
        format!("summon minecraft:item {} {y} {} {{Item:{{id:\"minecraft:emerald\",count:1}},PickupDelay:32767,Age:-32768}}", x - 4, z + 2),
        // Texts and items as a shop's plugins make them: it's in these that azalea's encoder may
        // write something else than it read.
        format!("summon minecraft:armor_stand {} {y} {} {{CustomName:{{text:\"Shop \",color:\"gold\",bold:1b,extra:[{{translate:\"block.minecraft.chest\",color:\"#12abef\"}},\" open\"]}},CustomNameVisible:1b,equipment:{{head:{{id:\"minecraft:diamond_helmet\",count:1,components:{{\"minecraft:enchantments\":{{\"minecraft:protection\":4}},\"minecraft:custom_name\":{{text:\"Crown\",italic:0b}},\"minecraft:lore\":[{{text:\"Old\",color:\"gray\"}}]}}}}}}}}", x - 5, z),
        format!("summon minecraft:item {} {y} {} {{Item:{{id:\"minecraft:diamond_sword\",count:1,components:{{\"minecraft:custom_name\":{{text:\"Blade\",color:\"red\"}},\"minecraft:damage\":7,\"minecraft:unbreakable\":{{}}}}}},PickupDelay:32767,Age:-32768}}", x - 5, z + 2),
        "scoreboard objectives add spike dummy \"Spike\"".to_owned(),
        "scoreboard objectives setdisplay sidebar spike".to_owned(),
        format!("scoreboard players set {BOT} spike 7"),
        "team add spike".to_owned(),
        format!("team join spike {BOT}"),
        "team modify spike prefix \"[S1] \"".to_owned(),
        "bossbar add s1:bar \"Spike\"".to_owned(),
        format!("bossbar set s1:bar players {BOT}"),
        format!("effect give {BOT} minecraft:speed 600 0"),
        format!("experience add {BOT} 40 points"),
        format!("clear {BOT}"),
        format!("give {BOT} minecraft:dirt 16"),
        format!("give {BOT} minecraft:diamond 3"),
        format!("give {BOT} minecraft:diamond_pickaxe[enchantments={{efficiency:3}}] 1"),
    ] {
        println!("  rcon> {command}\n        {}", rcon::run(&command));
    }
}

/// `server`: whether there is a harness to ask.
async fn join(report: &mut Report, hub: &Hub, bot: &Client, name: &str, server: bool) -> StandIn {
    let visitor = StandIn::join(name).await;
    let ok = wait(Duration::from_secs(20), || loaded(&visitor.client)).await;
    report.check("the stand-in is in play and says its world is loaded", ok, ok);
    // One moment for the resync's answer.
    sleep(Duration::from_millis(400)).await;
    {
        let tap = visitor.direct.tap.lock().unwrap();
        let since = |at: Option<Instant>| at.map_or(-1, |at| (at - visitor.direct.since).as_millis() as i64);
        println!("  time from the connection: login {} ms, last chunk {} ms, world loaded {} ms",
            since(tap.login_at), since(tap.chunks_at), since(tap.loaded_at));
        let failed: u32 = tap.failed.values().sum();
        report.check("every packet decodes to its last byte", failed == 0, format!("{failed} failed {:?}", tap.failed));
        if let Some(reason) = &tap.disconnect {
            report.check("not disconnected", false, reason);
        }
    }
    let join = hub.with(|h| h.join.clone());
    println!("  the join: {} packets, {} bytes, {} compressed, built in {} us", join.packets, join.raw_bytes,
        join.wire_bytes, join.build_us);
    let config = hub.with(|h| h.tally.configuration);
    println!("  with the configuration phase: {} bytes, {} compressed", join.raw_bytes + config.0, join.wire_bytes + config.1);
    println!("  by packet (count, compressed bytes): {:?}", join.by_name);
    report.check("no light and no chunk comes after a changed block", join.light_after_blocks == 0,
        format!("{} after one; {} changed blocks and {} light updates in the join", join.light_after_blocks, join.changed_blocks, join.light_updates));
    {
        let tap = visitor.direct.tap.lock().unwrap();
        report.check("every player's entity had its entry in the list when it came", tap.strangers.is_empty(),
            format!("{} players, without one: {:?}", tap.players, tap.strangers));
    }
    println!("  a world rebuilt from azalea's state at the same moment:");
    for line in hub.with(|h| h.tally.gap.clone()) {
        println!("    {line}");
    }
    if !ok {
        return visitor;
    }

    let ids = (*bot.component::<MinecraftEntityId>().unwrap(), *visitor.client.component::<MinecraftEntityId>().unwrap());
    report.check("the same entity ID", ids.0 == ids.1, format!("{} and {}", ids.0.0, ids.1.0));
    let here = position(&visitor.client);
    if server {
        let server = rcon::position(BOT).unwrap();
        report.check("the same position as the server's", near(here, server, 0.1), format!("{here:?} and {server:?}"));
    }
    let ours = position(bot);
    report.check("the same position as azalea's", ours.distance_to(here) < 0.1, format!("{ours:?} and {here:?}"));
    // Each has the server's packet at a frame of its own, so a heart that just grew back may
    // reach one of them 16 ms before the other.
    let read = || (**bot.component::<Health>().unwrap(), **visitor.client.component::<Health>().unwrap());
    wait(Duration::from_millis(300), || read().0 == read().1).await;
    let health = read();
    if server {
        println!("  the server says {}", rcon::run(&format!("data get entity {BOT} Health")));
    }
    report.check("the same health", health.0 == health.1, format!("{health:?}"));
    let (ours, theirs) = (own_slots(bot), own_slots(&visitor.client));
    report.check("the same inventory", ours == theirs, format!("bot [{}] client [{}]", show(&ours), show(&theirs)));
    let (chunks, missing, same, different) = settled_chunks(bot, &visitor.client).await;
    report.check("the same chunks", missing == 0 && different == 0 && chunks > 0,
        format!("{chunks} chunks, {missing} missing, {same} blocks the same, {different} different"));
    let count = (entities(bot), entities(&visitor.client));
    report.check("the same number of entities", count.0 == count.1, format!("{count:?}"));
    visitor
}

async fn play(report: &mut Report, hub: &Hub, bot: &Client, visitor: &StandIn) {
    let client = &visitor.client;
    // Walk.
    let before = position(client);
    client.set_direction(0., 0.);
    client.walk(WalkDirection::Forward);
    sleep(Duration::from_millis(1200)).await;
    client.walk(WalkDirection::None);
    sleep(Duration::from_millis(600)).await;
    let (after, server) = (position(client), rcon::position(BOT).unwrap());
    report.check("the client walked", before.distance_to(after) > 2., format!("{:.2} blocks", before.distance_to(after)));
    report.check("the server has the bot there", near(after, server, 0.05), format!("{after:?} and {server:?}"));
    let follows = position(bot);
    report.check("azalea's bot followed", near(follows, server, 0.05), format!("{follows:?}"));

    // Break a block: the ground one step ahead.
    let feet = after.to_block_pos_floor();
    let ground = BlockPos::new(feet.x, feet.y - 1, feet.z + 2);
    let was = block(client, ground);
    client.start_mining(ground);
    let gone = wait(S5, || block(bot, ground).is_some_and(|state| state.is_air())).await;
    sleep(Duration::from_millis(300)).await;
    let word = rcon::run(&format!("execute if block {} {} {} minecraft:air", ground.x, ground.y, ground.z));
    report.check("the client broke a block", gone && word.contains("passed"), format!("{was:?} is now {:?}, server: {word}", block(client, ground)));

    // Place one: the dirt, on the ground beside the hole.
    let dirt = own_slots(client).iter().position(|item| format!("{:?}", item.kind()) == "Dirt").unwrap();
    client.set_selected_hotbar_slot((dirt - 36) as u8);
    sleep(Duration::from_millis(200)).await;
    let base = BlockPos::new(feet.x + 2, feet.y - 1, feet.z);
    let on = base.up(1);
    let before = (block(client, base), block(client, on));
    client.block_interact(base);
    let placed = wait(S5, || block(bot, on).is_some_and(|state| !state.is_air())).await;
    sleep(Duration::from_millis(300)).await;
    // Not `if … dirt`: by day the grass around it grows over it, sometimes within the second.
    let word = rcon::run(&format!("execute unless block {} {} {} minecraft:air", on.x, on.y, on.z));
    report.check("the client placed a block", before.1.is_some_and(|b| b.is_air()) && placed && word.contains("passed"), format!("{:?}, before {before:?}, server: {word}", block(client, on)));
    let slot = bot.component::<Inventory>().unwrap().selected_hotbar_slot;
    report.check("azalea's bot holds the client's slot", usize::from(slot) == dirt - 36, slot);

    // A chest menu of the plugin, and an item moved in it.
    client.chat("/sell");
    let open = wait(S5, || open_menu(client).is_some_and(|(_, slots)| slots.iter().any(|s| !s.is_empty()))).await;
    report.check("the client's command opened a menu", open, format!("{:?}", open_menu(client).map(|m| (m.0, m.1.len()))));
    if let Some((id, slots)) = open_menu(client) {
        let diamonds = slots.iter().position(|item| format!("{:?}", item.kind()) == "Diamond").unwrap();
        click(client, id, QuickMoveClick::Left { slot: diamonds as u16 }.into());
        sleep(Duration::from_millis(700)).await;
        println!("  the client's menu: {}", show(&open_menu(client).unwrap().1));
        println!("  azalea's menu:     {}", show(&open_menu(bot).map(|m| m.1).unwrap_or_default()));
        println!("  rcon> harness state {BOT}\n        {}", rcon::run(&format!("harness state {BOT}")));
        close(client, id);
        sleep(Duration::from_millis(700)).await;
    }
    let word = rcon::run(&format!("data get entity {BOT} Inventory"));
    println!("  the server's inventory: {word}");
    println!("  the client's inventory: {}", show(&own_slots(client)));
    println!("  azalea's inventory:     {}", show(&own_slots(bot)));

    // Chat.
    client.chat("hello from the takeover");
    let heard = wait(S5, || visitor.direct.tap.lock().unwrap().chat.iter().any(|line| line.contains("hello from the takeover"))).await;
    report.check("the client's chat line came back from the server", heard,
        format!("{:?}", visitor.direct.tap.lock().unwrap().chat));
    client.chat("/balance");
    sleep(Duration::from_millis(700)).await;
    println!("  after /balance: {:?}", visitor.direct.tap.lock().unwrap().chat.last());
    let _ = hub;
}

async fn hand_back(report: &mut Report, hub: &Hub, bot: &Client, visitor: StandIn) {
    let corrections = teleports(hub);
    // The client goes in the middle of a step, a key down.
    visitor.client.set_direction(90., 0.);
    visitor.client.walk(WalkDirection::Forward);
    sleep(Duration::from_millis(500)).await;
    visitor.leave();
    let free = wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
    sleep(Duration::from_millis(700)).await;
    report.check("the bot has the session again", free, free);
    // It walks on at once, so a position read now is already another one: what counts is the
    // first step it told the server, against the client's last.
    let seams = hub.with(|h| h.seams.clone());
    report.check("the bot's first step is from where the client left it",
        seams.last().is_some_and(|(to_client, jump)| !to_client && *jump < 0.5), format!("to the client, blocks: {seams:.3?}"));
    let here = position(bot);
    println!("  what the server did to the bot's body: {:#?}", hub.with(|h| h.tally.pushed.clone()));
    bot::set_walking(bot, true);
    sleep(Duration::from_secs(4)).await;
    let (server, now) = (rcon::position(BOT).unwrap(), position(bot));
    report.check("the bot walks on", here.distance_to(now) > 1. && near(now, server, 1.), format!("{now:?} and {server:?}"));
    bot::set_walking(bot, false);
    sleep(Duration::from_millis(800)).await;
    let (server, here) = (rcon::position(BOT).unwrap(), position(bot));
    report.check("the bot stands where the server has it", near(here, server, 0.05), format!("{here:?} and {server:?}"));
    report.check("the server corrected nothing", teleports(hub) == corrections, format!("{} teleports", teleports(hub) - corrections));
    bot_menu(report, bot).await;
}

async fn bot_menu(report: &mut Report, bot: &Client) -> Option<i32> {
    bot.chat("/ah");
    let open = wait(S5, || open_menu(bot).is_some_and(|(_, slots)| slots.iter().any(|s| !s.is_empty()))).await;
    report.check("the bot opens a menu itself", open, format!("{:?}", open_menu(bot).map(|m| (m.0, show(&m.1).chars().take(160).collect::<String>()))));
    open_menu(bot).map(|(id, _)| id)
}

/// Shows what the bot's own state is worth: sends a ping both ways, one at a time.
async fn latency(hub: &Hub, visitor: &StandIn) {
    for id in 0..200 {
        visitor.direct.ping(1_000 + id);
        sleep(Duration::from_millis(5)).await;
        hub.ping_server(5_000 + id);
        sleep(Duration::from_millis(5)).await;
    }
    sleep(Duration::from_millis(300)).await;
    let stats = |mut all: Vec<u64>| {
        all.sort_unstable();
        let at = |q: f64| all.get(((all.len() as f64 - 1.) * q) as usize).copied().unwrap_or(0);
        format!("{} answers, median {} us, p95 {} us, max {} us", all.len(), at(0.5), at(0.95), at(1.))
    };
    println!("  server ping through the relay: {}", stats(visitor.direct.tap.lock().unwrap().rtt_us.clone()));
    println!("  server ping on the bot's line: {}", stats(hub.with(|h| h.direct_rtt_us.clone())));
}

pub fn numbers(hub: &Hub) {
    hub.with(|h| {
        let sizes = h.cache.sizes();
        let (raw, packed) = sizes.total();
        println!("  the cache: {raw} bytes raw, {packed} compressed packet by packet; {} chunks, {} entities, {} block entities",
            h.cache.chunks.len(), h.cache.entities.len(), h.cache.block_entities());
        for (part, (count, raw, packed)) in &sizes.parts {
            println!("    {part}: {count} pieces, {raw} bytes, {packed} compressed");
        }
        let each = |(count, ns): (u64, u128)| ns as f64 / 1000. / count.max(1) as f64;
        println!("  a packet of the game phase: {:.2} us to decode and {:.2} us to keep, over {} packets",
            each(h.decode_ns), each(h.keep_ns), h.decode_ns.0);
    });
}

pub fn tallies(hub: &Hub) {
    hub.with(|h| {
        println!("  the configuration rebuilt from azalea's state, against the server's:");
        for line in &h.tally.rebuilt {
            println!("    {line}");
        }
        println!("  packets azalea doesn't write back as they came (same, different):");
        for (name, (same, different)) in h.tally.fidelity.iter().filter(|(_, (_, different))| *different > 0) {
            println!("    {name}: {same}, {different}");
        }
        println!("  kinds of packet it does: {}", h.tally.fidelity.values().filter(|(_, different)| *different == 0).count());
        println!("  what the last join had written by azalea's encoder (same, different, as the server sent that kind):");
        for name in &h.tally.written {
            println!("    {name}: {:?}", h.tally.fidelity.get(*name));
        }
        println!("  packets azalea panicked on writing: {:?}", h.tally.panicked);
        println!("  the server's teleports, by who had the bot: {:?}; left open by the client: {}",
            h.tally.teleports_met, h.tally.teleports_left_open);
        println!("  the server's packets azalea couldn't decode: {:?}", h.tally.undecoded);
        println!("  the client's packets passed on: {:?}", h.tally.client_sent);
        println!("  the client's packets kept back: {:?}", h.tally.client_swallowed);
        println!("  the client's packets not decoded: {:?}", h.tally.client_undecoded);
        println!("  azalea's packets sent: {:?}", h.tally.bot_sent);
        println!("  azalea's packets kept back: {:?}", h.tally.bot_held_back);
        println!("  the server's packets: {:?}", h.tally.server_sent);
        println!("  keep-alive to the client, ms: {:?}", h.keep_alive_rtt);
    });
}

/// The join, a walk, the hand-back and the join again, on our own server: what can be tried
/// without the harness.
pub async fn trial(way: Way, hub: Arc<Hub>, bot: Client) -> bool {
    let mut report = Report { failed: Vec::new() };
    let r = &mut report;
    println!("== way {way:?}, our own server");
    let ready = wait(Duration::from_secs(20), || loaded(&bot)).await;
    r.check("the bot is in play", ready, ready);
    bot::set_walking(&bot, true);
    sleep(Duration::from_secs(3)).await;
    for name in ["Visitor1", "Visitor2"] {
        let visitor = join(r, &hub, &bot, name, false).await;
        {
            let (join, tap) = (hub.with(|h| h.join.clone()), visitor.direct.tap.lock().unwrap());
            r.check("the join had a lamp's light and the blocks that changed after it", join.light_updates > 0 && join.changed_blocks > 0,
                format!("{} and {}", join.light_updates, join.changed_blocks));
            r.check("a shopkeeper that isn't in the list came as well", tap.players == 2 && !tap.strangers.contains(&crate::fake::LISTED), tap.players);
            r.check("and the list is the bot's in the end", tap.listed.iter().eq([&crate::fake::LISTED]), format!("{:?}", tap.listed));
            r.check("both packs were offered, neither as required", tap.packs == [(false, false), (true, false)], format!("(in game, required) {:?}", tap.packs));
            let waited = tap.pack_answered_at.zip(tap.configured_at).map(|(answered, done)| done.checked_duration_since(answered));
            r.check("the configuration ended after the client's answer to the pack", matches!(waited, Some(Some(_))), format!("{waited:?}"));
        }
        let before = position(&visitor.client);
        visitor.client.walk(WalkDirection::Forward);
        sleep(Duration::from_secs(1)).await;
        let (there, follows) = (position(&visitor.client), position(&bot));
        r.check("the client walked", before.distance_to(there) > 2., format!("{before:?} to {there:?}"));
        r.check("azalea's bot followed", follows.distance_to(there) < 1., format!("{follows:?}"));
        if name == "Visitor1" {
            // The server's own way back into the configuration, while a person plays.
            let logins = |v: &StandIn| v.direct.tap.lock().unwrap().got["login"].0;
            crate::fake::RECONFIGURE.notify_one();
            let again = wait(Duration::from_secs(10), || logins(&visitor) == 2 && hub.with(|h| h.gate == Gate::Held)).await;
            sleep(Duration::from_millis(500)).await;
            let (there, here) = (position(&visitor.client), position(&bot));
            r.check("the server sent the session through the configuration, the client followed", again && there.distance_to(here) < 1.,
                format!("{:?}, {there:?} and {here:?}", hub.with(|h| h.gate)));
        }
        if name == "Visitor2" {
            hub.reconfigure_client();
            sleep(Duration::from_secs(3)).await;
            let (gate, logins) = (hub.with(|h| h.gate), visitor.direct.tap.lock().unwrap().got["login"].0);
            r.check("the client went through the configuration again", gate == Gate::Held && logins == 2, format!("{gate:?}, {logins}"));
        }
        visitor.leave();
        let free = wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
        r.check("the bot has the session again", free, free);
        let from = position(&bot);
        bot::set_walking(&bot, true);
        sleep(Duration::from_secs(2)).await;
        r.check("the bot walks on", from.distance_to(position(&bot)) > 1., format!("{from:?} to {:?}", position(&bot)));
    }
    println!("== a packet of the client's that can't be read");
    let visitor = join(r, &hub, &bot, "Visitor3", false).await;
    let unreadable = || crate::fake::UNREADABLE.load(std::sync::atomic::Ordering::Relaxed);
    let before = unreadable();
    visitor.direct.send_unreadable();
    let free = wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
    sleep(Duration::from_millis(500)).await;
    r.check("it never reached the server", unreadable() == before, format!("{} did", unreadable() - before));
    r.check("the bot has the session again", free, free);
    let told = visitor.direct.tap.lock().unwrap().disconnect.clone();
    r.check("the client was told why, and its connection ended", told.is_some() && *visitor.direct.closed.lock().unwrap(), format!("{told:?}"));
    let from = position(&bot);
    sleep(Duration::from_secs(2)).await;
    r.check("the bot walks on", from.distance_to(position(&bot)) > 1., format!("{from:?} to {:?}", position(&bot)));
    visitor.leave();
    numbers(&hub);
    tallies(&hub);
    faithful(r, &hub);
    println!("== way {way:?}: {}", if report.failed.is_empty() { "all passed".to_owned() } else { format!("FAILED: {:?}", report.failed) });
    report.failed.is_empty()
}

/// Whether what the join has written by azalea's encoder is of a kind azalea writes back as the
/// server sent it, as far as the server has sent that kind.
fn faithful(r: &mut Report, hub: &Hub) {
    hub.with(|h| {
        let unlike: Vec<_> = h.tally.written.iter().filter(|name| h.tally.fidelity.get(**name).is_some_and(|(_, unlike)| *unlike > 0)).collect();
        let unseen: Vec<_> = h.tally.written.iter().filter(|name| !h.tally.fidelity.contains_key(**name)).collect();
        r.check("the join writes no kind of packet that azalea writes otherwise than it read it", unlike.is_empty(),
            format!("{} kinds written, otherwise: {unlike:?}; never sent by the server, so not compared: {unseen:?}", h.tally.written.len()));
        let same = h.cache.resliced.iter().filter(|same| **same).count();
        r.check("entities' data and equipment are sent again byte for byte", same == h.cache.resliced.len(),
            format!("{same} of {}", h.cache.resliced.len()));
    });
}

/// A block's light, its text, an entity's data: the cache's word against the server's, which
/// sends all of it again to a bot that was away and came back.
async fn truth(r: &mut Report, hub: &Hub, bot: &Client) {
    let home = position(bot);
    let (x, y, z) = (home.x.floor() as i32, home.y.floor() as i32, home.z.floor() as i32);
    for command in [
        format!("setblock {} {y} {z} minecraft:glowstone", x + 3),
        format!("setblock {} {} {z} minecraft:lantern", x + 5, y + 20),
        format!("fill {} {} {} {} {} {} minecraft:stone", x - 6, y + 6, z - 6, x + 6, y + 6, z + 6),
        format!("setblock {} {y} {} minecraft:oak_sign{{front_text:{{messages:[\"a\",\"b\",\"c\",\"d\"]}}}}", x + 2, z + 2),
        format!("setblock {} {y} {} minecraft:air", x + 2, z + 3),
        format!("summon minecraft:armor_stand {} {y} {} {{ShowArms:1b,equipment:{{head:{{id:\"minecraft:iron_helmet\",count:1,components:{{\"minecraft:custom_name\":{{text:\"Hat\",color:\"red\"}}}}}}}},CustomName:{{text:\"Z\",color:\"gold\"}}}}", x + 2, z - 2),
        format!("data merge block {} {y} {} {{front_text:{{messages:[\"changed\",\"\",\"\",\"\"]}}}}", x + 2, z + 2),
    ] {
        println!("  rcon> {command}\n        {}", rcon::run(&command));
    }
    sleep(Duration::from_secs(2)).await;
    let before = hub.with(|h| h.cache.belief());
    println!("  rcon> tp away: {}", rcon::run(&format!("tp {BOT} {} {y} {}", x + 400, z)));
    sleep(Duration::from_secs(3)).await;
    println!("  rcon> tp back: {}", rcon::run(&format!("tp {BOT} {} {} {}", home.x, home.y, home.z)));
    sleep(Duration::from_secs(4)).await;
    let after = hub.with(|h| h.cache.belief());

    // The server tells a client of changed light only where that client doesn't work it out for
    // itself: at the edge of what it sees. So a chunk beside a changed block is another matter.
    let beside = |x: i32, z: i32| before.changed.iter().any(|(cx, cz)| (cx - x).abs() <= 1 && (cz - z).abs() <= 1);
    let excused = after.light.keys().filter(|key| beside(key.0, key.1)).count();
    let (mut same, mut stale, mut other) = (0, 0, Vec::new());
    for (key, fresh) in &after.light {
        if before.light.get(key).is_some_and(|had| had == fresh) {
            same += 1;
        } else if beside(key.0, key.1) {
            stale += 1;
        } else if before.light.keys().any(|had| (had.0, had.1) == (key.0, key.1)) {
            let kind = |light: Option<&Option<Box<[u8]>>>| match light {
                None => "not mentioned",
                Some(None) => "empty",
                Some(Some(data)) if data.iter().all(|b| *b == 0) => "dark",
                Some(Some(data)) if data.iter().all(|b| *b == 0xff) => "full",
                Some(Some(_)) => "mixed",
            };
            other.push(format!("{key:?}: had {}, is {}", kind(before.light.get(key)), kind(Some(fresh))));
        }
    }
    r.check("the cached light is the server's", other.is_empty(), format!("of {} sections, {excused} lie beside a changed block: {stale} of these differ, which is no failure; {} of the others differ: {:?}", same + stale + other.len(), other.len(), other.iter().take(8).collect::<Vec<_>>()));
    let wrong: Vec<_> = after.block_entities.iter().filter(|(at, fresh)| before.block_entities.get(at) != Some(fresh)).collect();
    r.check("the cached block entities are the server's", wrong.is_empty(), format!("{} the same, not: {:?}", after.block_entities.len() - wrong.len(),
        wrong.iter().map(|(at, fresh)| format!("{at:?} {fresh} was {:?}", before.block_entities.get(at))).collect::<Vec<_>>()));
    let own = bot.component::<MinecraftEntityId>().unwrap().0;
    let (mut same, mut wrong, mut gone, mut moved) = (0, Vec::new(), 0, 0);
    for (id, (at, data, equipment)) in after.entities.iter().filter(|(id, _)| **id != own) {
        let Some((had_at, had, had_equipment)) = before.entities.get(id) else {
            gone += 1;
            continue;
        };
        let differs: Vec<_> = data.iter().filter(|(index, item)| had.get(index) != Some(item)).collect();
        // A cow walks on while the bot is away.
        moved += u32::from(at.distance_to(*had_at) > 0.1);
        if differs.is_empty() && equipment == had_equipment {
            same += 1;
        } else {
            wrong.push(format!("{id}: {differs:?}, {equipment:?} was {had_equipment:?}, {at:?} was {had_at:?}"));
        }
    }
    r.check("the cached entities are the server's", wrong.is_empty(), format!("{same} the same ({moved} walked on), {gone} new, not: {wrong:?}"));
}

/// The hard moment of a hand-back: the server has moved the bot relative to where it stands, and
/// the client goes without having answered. The place is far from the world's middle, so that a
/// relative number taken for a place is far from the right one.
async fn left_open(r: &mut Report, hub: &Hub, bot: &Client) {
    level().await;
    for how in [Teleports::Silent, Teleports::Unseen] {
        println!("  the client's side of it: {how:?}");
        bot::set_walking(bot, false);
        rcon::run(&format!("tp {BOT} 30.5 -60 30.5 0 0"));
        sleep(Duration::from_secs(1)).await;
        let visitor = StandIn::join("Visitor7").await;
        let ok = wait(Duration::from_secs(10), || loaded(&visitor.client)).await;
        visitor.client.set_direction(0., 0.);
        visitor.client.walk(WalkDirection::Forward);
        sleep(Duration::from_millis(400)).await;
        *visitor.direct.teleports.lock().unwrap() = how;
        let open = hub.with(|h| h.tally.teleports_left_open);
        println!("  rcon> {}", rcon::run(&format!("execute as {BOT} at @s run tp @s ~3 ~ ~-4 ~45 ~10")));
        let meant = (rcon::position(BOT).unwrap(), rcon::numbers(BOT, "Rotation"));
        let before = teleports(hub);
        println!("  the client has walked on to {:?}", position(&visitor.client));
        visitor.leave();
        let free = wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
        let open = hub.with(|h| h.tally.teleports_left_open) - open;
        r.check("the client left a relative teleport open", ok && free && open > 0,
            format!("{open} open; {:?}", hub.with(|h| h.tally.teleports.last().cloned())));
        // Longer than the second after which azalea says where it is unasked.
        sleep(Duration::from_millis(1500)).await;
        let (server, here) = (rcon::position(BOT).unwrap(), position(bot));
        r.check("the bot is where the server meant it to be", near(here, server, 0.05) && near(here, meant.0, 0.3),
            format!("bot {here:?}, server {server:?}, meant {:?}", meant.0));
        let look = *bot.component::<LookDirection>().unwrap();
        r.check("and looks where it was meant to", matches!(meant.1[..], [y, x]
            if (f64::from(look.y_rot()) - y).abs() < 1. && (f64::from(look.x_rot()) - x).abs() < 1.), format!("{look:?}, meant {:?}", meant.1));
        r.check("the server corrected nothing after that", teleports(hub) == before, format!("{} teleports", teleports(hub) - before));
    }
}

/// Changes of hands at any moment: the bot walks, the client leaves with its keys down, and the
/// server teleports the bot in between: as the client joins, while it plays, as it leaves, and,
/// in every fourth round, so that the client goes without having answered. A change of hands is
/// over in about three frames, too short for the console to hit. So half of the rounds that
/// aim at one make it last a second; in the others the client moves at a random moment.
/// The height is given as a number: a teleport relative to a bot that falls puts it into the
/// ground whoever plays, and the server then corrects that.
async fn hands(r: &mut Report, hub: &Hub, bot: &Client, rounds: u32) {
    let mut dice = 0x2545_f491_u64;
    let mut roll = |below: u64| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        dice % below
    };
    let (mut good, mut ours, mut extra) = (0, 0, 0);
    let before = teleports(hub);
    let (met_before, open_before) = hub.with(|h| (h.tally.teleports_met.clone(), h.tally.teleports_left_open));
    let teleport = |to: &str| {
        let command = format!("tp {BOT} {to}");
        std::thread::spawn(move || rcon::run(&command))
    };
    for round in 0..rounds {
        bot::set_walking(bot, true);
        sleep(Duration::from_millis(300 + roll(700))).await;
        let mut asked = None;
        let long = round % 8 == 0 || round % 8 == 2;
        if round % 4 == 0 {
            ours += 1;
            if !long {
                asked = Some(teleport("~31 -60 ~30"));
                sleep(Duration::from_millis(roll(400))).await;
            }
        }
        if round % 8 == 0 {
            hub.with(|h| h.settle = 60);
        }
        let visitor = StandIn::join("Visitor3").await;
        if round % 8 == 0 {
            wait(S5, || hub.with(|h| matches!(h.gate, Gate::Attaching { .. }))).await;
            teleport("~31 -60 ~30").join().unwrap();
        }
        let ok = wait(Duration::from_secs(10), || loaded(&visitor.client)).await;
        visitor.client.set_direction(roll(360) as f32, 0.);
        visitor.client.walk(WalkDirection::Forward);
        visitor.client.set_jumping(roll(2) == 0);
        sleep(Duration::from_millis(roll(600))).await;
        let feet = position(&visitor.client).to_block_pos_floor();
        let ground = BlockPos::new(feet.x + 1, feet.y - 1, feet.z);
        if block(&visitor.client, ground).is_some_and(|state| !state.is_air()) {
            visitor.client.start_mining(ground);
        }
        sleep(Duration::from_millis(roll(900))).await;
        let mut meant = None;
        match round % 4 {
            1 => {
                ours += 1;
                teleport("~30 -60 ~31").join().unwrap();
            }
            2 => {
                ours += 1;
                if long {
                    hub.with(|h| h.settle = 60);
                } else {
                    asked = Some(teleport("~29 -60 ~30"));
                    sleep(Duration::from_millis(roll(500))).await;
                }
            }
            3 => {
                ours += 1;
                *visitor.direct.teleports.lock().unwrap() = Teleports::Silent;
                teleport("~23 -60 ~37").join().unwrap();
                meant = rcon::position(BOT);
            }
            _ => {}
        }
        let failed = visitor.direct.tap.lock().unwrap().failed.len();
        let left = position(&visitor.client);
        visitor.leave();
        if round % 8 == 2 {
            wait(S5, || hub.with(|h| matches!(h.gate, Gate::Detaching { .. }))).await;
            teleport("~29 -60 ~30").join().unwrap();
        }
        if let Some(asked) = asked {
            asked.join().unwrap();
        }
        let free = wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
        hub.with(|h| h.settle = 2);
        bot::set_walking(bot, false);
        sleep(Duration::from_millis(900)).await;
        let (server, here) = (rcon::position(BOT).unwrap(), position(bot));
        if teleports(hub) - before > ours + extra {
            extra = teleports(hub) - before - ours;
            println!("  round {round}: a teleport of the server's own; the client left at {left:?}, the bot is at {here:?}: {:?}",
                hub.with(|h| h.tally.teleports.iter().rev().take(3).cloned().collect::<Vec<_>>()));
        }
        // The bot has walked on for a frame or two before it was told to stand.
        let there = meant.is_none_or(|meant| near(here, meant, 1.5));
        if ok && free && failed == 0 && near(here, server, 0.05) && there {
            good += 1;
        } else {
            println!("  round {round}: loaded {ok}, free {free}, {failed} not decoded, {here:?} and {server:?}, meant {meant:?}");
        }
    }
    hub.with(|h| {
        let met: Vec<_> = h.tally.teleports_met.iter()
            .map(|(who, now)| format!("{who}: {}", now - met_before.get(who).copied().unwrap_or(0))).collect();
        println!("  the {ours} teleports came while {}; the client left {} open", met.join(", "), h.tally.teleports_left_open - open_before);
    });
    let seams = hub.with(|h| h.seams.clone());
    let worst = |to_client| seams.iter().filter(|(to, _)| *to == to_client).map(|(_, jump)| *jump).fold(0., f64::max);
    r.check("no jump at a change of hands", worst(true) < 0.5 && worst(false) < 0.5,
        format!("{} changes, at most {:.3} blocks to the client and {:.3} back", seams.len(), worst(true), worst(false)));
    r.check("changes of hands without a difference", good == rounds, format!("{good} of {rounds}"));
    r.check("the server corrected nothing of its own accord", teleports(hub) - before == ours,
        format!("{} teleports, {ours} of them ours", teleports(hub) - before));
}

/// What a session meets while a person plays: a death, another world, a second client.
async fn turns(r: &mut Report, hub: &Hub, bot: &Client) {
    let visitor = join(r, hub, bot, "Visitor4", true).await;
    let refused = crate::wire::refused(([127, 0, 0, 1], crate::listener::PORT).into(), "Visitor5").await;
    r.check("a second client is refused while one plays", refused.is_some(), format!("{refused:?}"));
    let sent = |name: &str| hub.with(|h| h.tally.server_sent.get(name).copied().unwrap_or(0));
    let before = (sent("player_combat_kill"), sent("respawn"));
    println!("  rcon> kill: {}", rcon::run(&format!("kill {BOT}")));
    sleep(Duration::from_secs(3)).await;
    let died = (sent("player_combat_kill") - before.0, sent("respawn") - before.1);
    let health = (rcon::data(BOT, "Health"), **visitor.client.component::<Health>().unwrap(), **bot.component::<Health>().unwrap());
    r.check("the bot died, and the client respawned it", died == (1, 1) && rcon::alive(BOT) && health.1 > 0. && health.2 > 0.,
        format!("(deaths, respawns) {died:?}, health by the server, the client and the bot {health:?}"));
    let (server, there, here) = (rcon::position(BOT), position(&visitor.client), position(bot));
    r.check("all three have it in the same place", server.is_some_and(|s| near(there, s, 0.1) && near(here, s, 0.1)), format!("{server:?} {there:?} {here:?}"));
    println!("  rcon> to the nether: {}", rcon::run(&format!("execute in minecraft:the_nether run tp {BOT} 0 90 0")));
    sleep(Duration::from_secs(6)).await;
    let (server, there, here) = (rcon::position(BOT), position(&visitor.client), position(bot));
    let world = |client: &Client| client.component::<WorldName>().unwrap().0.to_string();
    let worlds = (rcon::data(BOT, "Dimension"), world(&visitor.client), world(bot), visitor.direct.tap.lock().unwrap().dimension.clone());
    let nether = "minecraft:the_nether";
    r.check("both followed into the other world", worlds.0.contains(nether) && [&worlds.1, &worlds.2, &worlds.3].iter().all(|w| *w == nether),
        format!("by the server, the client, the bot and the client's packets {worlds:?}"));
    r.check("to the same place", server.is_some_and(|s| near(there, s, 0.5) && near(here, s, 0.5)), format!("{server:?} {there:?} {here:?}"));
    let (chunks, missing, same, different) = settled_chunks(bot, &visitor.client).await;
    r.check("the same chunks there", missing == 0 && different == 0, format!("{chunks} chunks, {missing} missing, {same} the same, {different} different"));
    visitor.leave();
    let free = wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
    r.check("the bot has the session again", free, free);
    numbers(hub);
    println!("== the join, in a generated world");
    let visitor = join(r, hub, bot, "Visitor6", true).await;
    visitor.leave();
    wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
    println!("  rcon> back: {}", rcon::run(&format!("execute in minecraft:overworld run tp {BOT} 0 -60 0")));
    sleep(Duration::from_secs(4)).await;
    println!("  rcon> pos: {:?}, bot {:?}", rcon::position(BOT), position(bot));
}

/// The person closes the game at the death screen.
async fn left_dead(r: &mut Report, hub: &Hub, bot: &Client) {
    let visitor = StandIn::join("Visitor8").await;
    let ok = wait(Duration::from_secs(10), || loaded(&visitor.client)).await;
    visitor.direct.stays_dead.store(true, std::sync::atomic::Ordering::Relaxed);
    println!("  rcon> kill: {}", rcon::run(&format!("kill {BOT}")));
    sleep(Duration::from_secs(2)).await;
    let health = rcon::data(BOT, "Health");
    r.check("the bot is dead while the client looks on", ok && health.starts_with("0.0"), &health);
    visitor.leave();
    let free = wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
    sleep(Duration::from_secs(3)).await;
    let health = (rcon::data(BOT, "Health"), **bot.component::<Health>().unwrap());
    r.check("the bot is alive again after the hand-back", free && rcon::alive(BOT) && health.1 > 0., format!("by the server and the bot {health:?}"));
    let from = position(bot);
    bot::set_walking(bot, true);
    sleep(Duration::from_secs(3)).await;
    let (server, here) = (rcon::position(BOT).unwrap(), position(bot));
    r.check("and walks", from.distance_to(here) > 1. && near(here, server, 1.), format!("{from:?} to {here:?}, server {server:?}"));
    bot::set_walking(bot, false);
}

/// Joins a `serve` that runs elsewhere, as the user's own client would.
pub async fn visit() {
    let visitor = StandIn::join("Visitor").await;
    let ok = wait(Duration::from_secs(10), || loaded(&visitor.client)).await;
    println!("in play: {ok}, at {:?}", position(&visitor.client));
    visitor.client.walk(WalkDirection::Forward);
    sleep(Duration::from_secs(2)).await;
    visitor.client.walk(WalkDirection::None);
    visitor.client.chat("hello from the takeover");
    sleep(Duration::from_secs(2)).await;
    println!("leaves at {:?}", position(&visitor.client));
    visitor.leave();
}

pub async fn deep(way: Way, hub: Arc<Hub>, bot: Client) -> bool {
    let mut report = Report { failed: Vec::new() };
    let r = &mut report;
    println!("== way {way:?}: the harder part");
    let ready = wait(Duration::from_secs(20), || loaded(&bot)).await;
    r.check("the bot is in play", ready, ready);
    level().await;
    println!("== the cache against the server");
    truth(r, &hub, &bot).await;
    println!("== a death, another world, a second client");
    turns(r, &hub, &bot).await;
    println!("== the client leaves the bot dead");
    left_dead(r, &hub, &bot).await;
    println!("== the client leaves a teleport open");
    left_open(r, &hub, &bot).await;
    println!("== changes of hands");
    println!("  rcon> tp: {}", rcon::run(&format!("tp {BOT} 30.5 -60 30.5")));
    sleep(Duration::from_secs(1)).await;
    hands(r, &hub, &bot, 60).await;
    tallies(&hub);
    faithful(r, &hub);
    println!("== way {way:?}: {}", if report.failed.is_empty() { "all passed".to_owned() } else { format!("FAILED: {:?}", report.failed) });
    report.failed.is_empty()
}

pub async fn run(way: Way, hub: Arc<Hub>, bot: Client, long: bool) -> bool {
    let mut report = Report { failed: Vec::new() };
    let r = &mut report;
    println!("== way {way:?}: the bot alone");
    let ready = wait(Duration::from_secs(20), || loaded(&bot)).await;
    r.check("the bot is in play", ready, ready);
    println!("  rcon> harness reset\n        {}", rcon::run("harness reset"));
    println!("  rcon> harness fill 60\n        {}", rcon::run("harness fill 60"));
    level().await;
    furnish(rcon::position(BOT).unwrap());
    bot::set_walking(&bot, true);
    sleep(Duration::from_secs(6)).await;
    numbers(&hub);

    println!("== step 1: the join");
    let visitor = join(r, &hub, &bot, "Visitor1", true).await;
    println!("== step 2: playing");
    play(r, &hub, &bot, &visitor).await;
    println!("== the relay's latency");
    latency(&hub, &visitor).await;
    if long {
        println!("== held for 70 s: the server's keep-alives");
        sleep(Duration::from_secs(70)).await;
        let word = rcon::run("list");
        r.check("still there after 70 s", word.contains(BOT), word);
    }
    let earlier = visitor.direct.tap.lock().unwrap().acks.iter().copied().max().unwrap_or(0);
    println!("== step 3: the hand-back");
    hand_back(r, &hub, &bot, visitor).await;

    println!("== step 4: a second takeover, with the bot's menu open");
    let menu = open_menu(&bot);
    let visitor = join(r, &hub, &bot, "Visitor2", true).await;
    let same = open_menu(&visitor.client);
    r.check("the client has the bot's menu open", menu.is_some() && same == menu,
        format!("{:?} and {:?}", menu.as_ref().map(|m| m.0), same.as_ref().map(|m| m.0)));
    if let Some((id, slots)) = same {
        // The auction house's next page.
        println!("  the menu: {}", show(&slots));
        let next = slots.iter().position(|item| format!("{:?}", item.kind()) == "Arrow");
        if let Some(next) = next {
            click(&visitor.client, id, PickupClick::Left { slot: Some(next as u16) }.into());
            sleep(Duration::from_millis(700)).await;
            let now = open_menu(&visitor.client);
            r.check("a click in it reaches the server", now.as_ref().is_some_and(|now| now.1 != slots),
                format!("{:?}", now.map(|m| (m.0, show(&m.1).chars().take(200).collect::<String>()))));
        }
    }
    println!("== the client is sent through the configuration phase again");
    let logins = visitor.direct.tap.lock().unwrap().got.get("login").copied();
    hub.reconfigure_client();
    let again = wait(Duration::from_secs(15), || {
        visitor.direct.tap.lock().unwrap().got.get("login").copied() != logins && loaded(&visitor.client)
    }).await;
    sleep(Duration::from_millis(500)).await;
    r.check("the client is in play again", again, format!("{:?}", hub.with(|h| h.gate)));
    let (server, here) = (rcon::position(BOT).unwrap(), position(&visitor.client));
    r.check("the client stands where the server has it", near(here, server, 0.05), format!("{here:?} and {server:?}"));
    // This client counts its changes of blocks from the start again, in a session where an
    // earlier one has counted further.
    let feet = here.to_block_pos_floor();
    let ground = BlockPos::new(feet.x + 1, feet.y - 1, feet.z + 1);
    let was = block(&visitor.client, ground);
    visitor.client.start_mining(ground);
    let gone = wait(S5, || block(&bot, ground).is_some_and(|state| state.is_air())).await;
    sleep(Duration::from_millis(300)).await;
    let word = rcon::run(&format!("execute if block {} {} {} minecraft:air", ground.x, ground.y, ground.z));
    let acks = visitor.direct.tap.lock().unwrap().acks.clone();
    r.check("a later client's changes of blocks count from the start, and the server takes them",
        was.is_some_and(|b| !b.is_air()) && gone && word.contains("passed") && acks.first().is_some_and(|first| *first <= earlier),
        format!("acknowledged {acks:?}, an earlier client up to {earlier}, server: {word}"));
    visitor.leave();
    let free = wait(S5, || hub.with(|h| h.gate == Gate::Free)).await;
    r.check("the bot has the session again", free, free);
    r.check("no menu is open any more", open_menu(&bot).is_none(), open_menu(&bot).is_none());
    println!("  rcon> harness state {BOT}\n        {}", rcon::run(&format!("harness state {BOT}")));
    let word = rcon::run("list");
    r.check("one player on the server, the bot", word.contains(BOT) && word.contains("1 of"), word);

    println!("== the numbers at the end");
    numbers(&hub);
    tallies(&hub);
    faithful(r, &hub);
    println!("== way {way:?}: {}", if report.failed.is_empty() { "all passed".to_owned() } else { format!("FAILED: {:?}", report.failed) });
    report.failed.is_empty()
}
