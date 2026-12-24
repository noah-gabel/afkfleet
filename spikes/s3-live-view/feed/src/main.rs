//! Throwaway (Plan.md P18.4): what the world around a bot costs to read, encode and send.
//!
//! - `s3-feed states <out.json>`: every block state's name, in the order of its number.
//! - `s3-feed shapes <out.json>`: azalea's outline of every state, for a view with no jar.
//! - `s3-feed record <place> <seconds> <out folder> [port] [bots]`: a bot (or several) joins
//!   the local server, takes the snapshot in every form, follows the changes and the
//!   entities, and writes the numbers and a recording for the page.
//!
//! It dials 127.0.0.1 and nothing else.

mod form;
mod watch;

use std::time::Duration;

use azalea::block::BlockState;
use azalea::physics::collision::BlockWithShape as _;
use azalea::protocol::account::Account;
use azalea::{ClientBuilder, NoState};

async fn handle(bot: azalea::Client, event: azalea::Event, _state: NoState) {
    match event {
        azalea::Event::Disconnect(reason) => {
            println!("disconnected: {reason:?}");
            bot.exit();
        }
        azalea::Event::ConnectionFailed(reason) => {
            println!("no connection: {reason:?}");
            bot.exit();
        }
        _ => {}
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["states", out] => {
            let names: Vec<String> = (0..=BlockState::MAX_ID)
                .filter_map(|id| BlockState::try_from(id).ok())
                .map(form::state_name)
                .collect();
            println!(
                "{} states, {} bytes of names",
                names.len(),
                names.iter().map(String::len).sum::<usize>()
            );
            std::fs::write(out, serde_json::to_vec(&names)?)?;
            Ok(())
        }
        // What azalea itself knows of a state's form: the drawing's fallback with no jar.
        ["shapes", out] => {
            let mut all = serde_json::Map::new();
            let (mut none, mut cube, mut boxes, mut bytes, mut most) = (0, 0, 0, 0, 0);
            for id in 0..=BlockState::MAX_ID {
                let Ok(state) = BlockState::try_from(id) else {
                    continue;
                };
                let shape = state.base_outline_shape().to_aabbs();
                let whole = |aabb: &azalea::core::aabb::Aabb| {
                    let (a, b) = (aabb.min, aabb.max);
                    a.x == 0.0 && a.y == 0.0 && a.z == 0.0 && b.x == 1.0 && b.y == 1.0 && b.z == 1.0
                };
                let sixteenths: Vec<[f64; 6]> = shape
                    .iter()
                    .map(|one| {
                        [one.min.x, one.min.y, one.min.z, one.max.x, one.max.y, one.max.z]
                            .map(|part| part * 16.0)
                    })
                    .collect();
                all.insert(form::state_name(state), serde_json::json!(sixteenths));
                match shape.as_slice() {
                    [] => none += 1,
                    [one] if whole(one) => cube += 1,
                    list => {
                        boxes += 1;
                        most = most.max(list.len());
                        // Six bytes a box, in sixteenths.
                        bytes += 1 + 6 * list.len();
                    }
                }
            }
            println!("no outline {none}, a whole cube {cube}, boxes {boxes} ({bytes} bytes for all, at most {most} boxes)");
            std::fs::write(out, serde_json::to_vec(&all)?)?;
            Ok(())
        }
        ["record", place, seconds, out, rest @ ..] => {
            let port: u16 = rest.first().map_or(Ok(25565), |port| port.parse())?;
            let bots: usize = rest.get(1).map_or(Ok(1), |bots| bots.parse())?;
            std::fs::create_dir_all(out)?;
            let seconds: u64 = seconds.parse()?;
            let threads: Vec<_> = (0..bots)
                .map(|number| {
                    let plan = watch::Plan {
                        place: (*place).to_owned(),
                        span: Duration::from_secs(seconds),
                        out: (*out).to_owned(),
                        // Of several bots the first is watched; the others only stand there.
                        watched: number == 0,
                    };
                    std::thread::Builder::new()
                        .stack_size(16 * 1024 * 1024)
                        .spawn(move || run(number, port, plan))
                })
                .collect::<Result<_, _>>()?;
            for thread in threads {
                let _ = thread.join();
            }
            Ok(())
        }
        _ => Err(
            "s3-feed states <out.json> | shapes <out.json> | record <place> <seconds> <out folder> [port] [bots]"
                .into(),
        ),
    }
}

/// One bot on a thread of its own, as a fleet-mc session runs.
fn run(number: usize, port: u16, plan: watch::Plan) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime starts");
    let local = tokio::task::LocalSet::new();
    let address = format!("127.0.0.1:{port}");
    local.block_on(&runtime, async move {
        ClientBuilder::new()
            .set_handler(handle)
            .add_plugins(watch::WatchPlugin(plan))
            .reconnect_after(None)
            .start(
                Account::offline(&format!("ViewBot{number}")),
                address.as_str(),
            )
            .await;
    });
}
