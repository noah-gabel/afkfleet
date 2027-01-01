//! What a live view would see (S7.md, "The live view"): the blocks and entities around the bot as
//! azalea holds them, written to a file, once from a direct connection and once from the chain.
//! `world.sh` builds the place, runs this both ways and compares.
//!
//! `world blocks <function file>` writes the commands that place one of every block state there
//! is, in layers with a gap between any two; `world dump <address> <name on the server> <file>`
//! joins, goes there and writes what azalea holds.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use azalea::app::{App, Update};
// The `Resource` derive names its crate as `bevy_ecs`.
use azalea::ecs as bevy_ecs;
use azalea::block::BlockState;
use azalea::ecs::prelude::*;
use azalea::entity::metadata::CustomName;
use azalea::entity::{EntityKindComponent, LocalEntity, Position};
use azalea::local_player::WorldHolder;
use azalea::BlockPos;
use fleet_core::mc::{ConnectParams, MinecraftConnector as _, SessionCredentials, SessionEvent, SessionEvents as _, SessionHandle as _};
use fleet_core::net::TargetPolicy;
use fleet_mc::{AzaleaConnector, McConfig};

/// The 5×5 chunks around the bot, its corner and its side.
const LOW: i32 = 2016;
const SIDE: i32 = 80;
/// The lowest layer, just above the flat world's grass, and how many there are.
const FLOOR: i32 = -58;
const LAYERS: i32 = 24;

/// A state's name with its properties in the alphabet's order, as vanilla writes them.
fn name(state: BlockState) -> String {
    let block = state.to_trait();
    let mut properties: Vec<_> = block.property_map().into_iter().collect();
    properties.sort_unstable();
    let list: Vec<_> = properties.iter().map(|(name, value)| format!("{name}={value}")).collect();
    if list.is_empty() { block.id().to_owned() } else { format!("{}[{}]", block.id(), list.join(",")) }
}

/// Where the state with this number stands.
fn place(number: i32) -> BlockPos {
    let row = SIDE / 2;
    BlockPos::new(LOW + number % row * 2, FLOOR + number / (row * row) * 2, LOW + number / row % row * 2)
}

fn blocks(file: &str) {
    let lines: Vec<String> = (0..=BlockState::MAX_ID)
        .filter_map(|id| BlockState::try_from(id).ok())
        .map(|state| {
            let at = place(i32::from(state.id()));
            // `strict` places it as it is: no neighbour changes it, and it changes none.
            format!("setblock {} {} {} {} strict", at.x, at.y, at.z, name(state).trim_start_matches("minecraft:"))
        })
        .collect();
    std::fs::write(file, lines.join("\n")).unwrap();
    println!("{} states", lines.len());
}

type Seen = Arc<Mutex<Option<(Vec<String>, Vec<String>)>>>;

#[derive(Resource)]
struct Ask(Seen, Arc<std::sync::atomic::AtomicBool>);

fn read(
    ask: Res<Ask>,
    me: Query<&WorldHolder, With<LocalEntity>>,
    others: Query<(&EntityKindComponent, &Position, Option<&CustomName>), Without<LocalEntity>>,
) {
    if !ask.1.swap(false, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Ok(holder) = me.single() else { return };
    let world = holder.shared.read();
    let mut states = Vec::new();
    for number in 0..=i32::from(BlockState::MAX_ID) {
        let at = place(number);
        states.push(world.chunks.get_block_state(at).map_or("missing".into(), name));
    }
    // What stands between them should be air, but for the ground.
    let mut between: BTreeMap<String, usize> = BTreeMap::new();
    for y in FLOOR..FLOOR + LAYERS * 2 {
        for z in LOW..LOW + SIDE {
            for x in LOW..LOW + SIDE {
                if (x - LOW) % 2 + (z - LOW) % 2 + (y - FLOOR) % 2 != 0 {
                    let state = world.chunks.get_block_state(BlockPos::new(x, y, z)).map_or("missing".into(), name);
                    *between.entry(state).or_default() += 1;
                }
            }
        }
    }
    println!("S7 between them: {between:?}");
    let mut entities: Vec<String> = others
        .iter()
        .map(|(kind, at, custom)| {
            let custom = custom.and_then(|name| name.0.as_ref()).map(ToString::to_string);
            format!("{:?} at {:.1} {:.1} {:.1} name={custom:?}", kind.0, at.x, at.y, at.z)
        })
        .collect();
    entities.sort();
    *ask.0.lock().unwrap() = Some((states, entities));
}

fn rcon(command: &str) -> String {
    let out = std::process::Command::new("docker").args(["exec", "afkfleet-s7-paper-1", "rcon", command]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

async fn dump(address: &str, player: &str, file: &str) {
    assert!(address.starts_with("127.0.0.1:"), "loopback only");
    let seen: Seen = Arc::default();
    let now = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (for_app, asked) = (Arc::clone(&seen), Arc::clone(&now));
    let connector = AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked).with_app_hook(move |_, app: &mut App| {
        app.insert_resource(Ask(Arc::clone(&for_app), Arc::clone(&asked))).add_systems(Update, read);
    });
    let params = ConnectParams {
        bot_id: "018bcfe5-6800-7bab-abab-000000000001".parse().unwrap(),
        server: address.parse().unwrap(),
        credentials: SessionCredentials::Offline { username: "AfkBot1".parse().unwrap() }.into(),
        connect_timeout: Duration::from_secs(60),
    };
    let (session, mut events) = connector.connect(params).await.unwrap();
    let heard = tokio::spawn(async move {
        while let Some(event) = events.next().await {
            if matches!(event, SessionEvent::Disconnected(_) | SessionEvent::ConnectionFailed(_)) {
                println!("S7 {event:?}");
            }
        }
    });
    tokio::time::sleep(Duration::from_secs(5)).await;
    // The first login after a start of the rig can take longer than that.
    let mut told = String::new();
    for _ in 0..30 {
        told = rcon(&format!("tp {player} {} 0 {}", LOW + SIDE / 2, LOW + SIDE / 2));
        if told.starts_with("Teleported") {
            break;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    println!("S7 {told}");
    tokio::time::sleep(Duration::from_secs(15)).await;
    now.store(true, std::sync::atomic::Ordering::Relaxed);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (states, entities) = seen.lock().unwrap().take().expect("azalea's world was read");
    std::fs::write(format!("{file}.states"), states.join("\n")).unwrap();
    std::fs::write(format!("{file}.entities"), entities.join("\n")).unwrap();
    println!("S7 {} states, {} entities", states.len(), entities.len());
    session.disconnect().await;
    heard.abort();
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["blocks", file] => blocks(file),
        ["dump", address, player, file] => dump(address, player, file).await,
        _ => eprintln!("world blocks <file> | world dump <address> <name on the server> <file>"),
    }
}
