//! Spike S1 (Plan.md, P18.1): a vanilla client takes a running bot's session over, plays as the
//! bot and hands it back. Throwaway code; the answer is `docs/spikes/S1.md`.
//!
//! - `s1-takeover serve [a|b]`: the bot walks its square on the Paper harness and the listener
//!   waits for a real client on `127.0.0.1:25599`.
//! - `s1-takeover check [a|b] [long]`: the four steps with a second azalea client in its place.
//! - `s1-takeover check [a|b] deep`: a death, another world, sixty changes of hands, and the cache
//!   against what the server sends afresh.
//! - `s1-takeover visit`: a second azalea client joins a `serve` that runs in another window, walks
//!   and leaves.
//! - `s1-takeover try [a|b]`: the join alone, with a server of our own in the harness's place.

mod bot;
mod cache;
mod fake;
mod hub;
mod listener;
mod rcon;
mod scenario;
mod standin;
mod way_a;
mod wire;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use azalea::Client;
use hub::{Hub, Way};
use wire::{Meter, Raw, login, spawn_writer};

/// The bot's offline name on the harness.
pub const BOT: &str = "AfkBot1";
const SERVER: ([u8; 4], u16) = ([127, 0, 0, 1], 25567);

async fn session(way: Way, server: SocketAddr) -> (Arc<Hub>, Client) {
    let joined = login(server, BOT).await;
    println!("the server's login: {:#?}", joined.login_order);
    let out = spawn_writer(joined.writer, Arc::new(Meter::default()));
    let hub = Arc::new(Hub::new(way, out, joined.profile.clone(), joined.session_id));
    let mut reader = joined.reader;
    let from_server = hub.clone();
    tokio::spawn(async move {
        loop {
            match reader.read().await {
                Ok(raw) => from_server.server_packet(Raw::from(raw)),
                Err(e) => {
                    println!("the server closed the bot's connection: {e}");
                    std::process::exit(2);
                }
            }
        }
    });
    let bot = bot::spawn("bot", joined.profile, hub.clone());
    tokio::spawn(listener::run(hub.clone()));
    (hub, bot)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let way = if args.iter().any(|arg| arg == "a") { Way::A } else { Way::B };
    if args.first().is_some_and(|arg| arg == "visit") {
        return scenario::visit().await;
    }
    let trial = args.first().is_some_and(|arg| arg == "try");
    // The harness is only ever joined when it's asked for: a trial has a server of its own.
    let server = if trial { fake::start().await } else { SERVER.into() };
    let (hub, bot) = session(way, server).await;
    if trial {
        std::process::exit(i32::from(!scenario::trial(way, hub, bot).await));
    }
    if args.first().is_some_and(|arg| arg == "check") {
        if args.iter().any(|arg| arg == "deep") {
            std::process::exit(i32::from(!scenario::deep(way, hub, bot).await));
        }
        let good = scenario::run(way, hub, bot, args.iter().any(|arg| arg == "long")).await;
        std::process::exit(i32::from(!good));
    }
    println!("way {way:?}: join 127.0.0.1:{} with a Minecraft 26.4.1 client", listener::PORT);
    tokio::time::sleep(Duration::from_secs(3)).await;
    bot::set_walking(&bot, true);
    let (mut last, mut held) = (String::new(), false);
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let at = scenario::position(&bot);
        let line = hub.with(|h| {
            format!("{:?}, bot at {:.1} {:.1} {:.1}, corrections by the server {}, packets not understood {}",
                h.gate, at.x, at.y, at.z,
                h.tally.server_sent.get("player_position").copied().unwrap_or(0),
                h.tally.undecoded.values().chain(h.tally.client_undecoded.values()).sum::<u32>())
        });
        if line != last {
            println!("{line}");
            last = line;
        }
        let now = hub.with(|h| h.gate == hub::Gate::Held);
        if held && !now {
            println!("== the client has left; since the start:");
            scenario::tallies(&hub);
        }
        held = now;
    }
}
