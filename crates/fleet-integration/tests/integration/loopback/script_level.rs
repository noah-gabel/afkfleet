//! The script API level an agent runs, as its hello says it (ADR-0036,
//! D13; Plan.md P17.25; ADR-0058, S7): the server sends a scripted mode
//! only to a stream whose hello names its level, so the real agent's hello
//! names the newest it runs, and the server keeps it with the stream.

use fleet_core::script::ScriptApiLevel;

use crate::harness::agent::RunOptions;
use crate::harness::server::ServerOptions;
use crate::harness::world::World;

#[tokio::test]
async fn a_live_agents_level_is_the_newest_its_hello_says() {
    let world = World::new(ServerOptions::default()).await;
    let mut agent = world.agent("agent-a").await;
    agent.start(&world.ledger, RunOptions::capacity(1));
    let level = || {
        world
            .server
            .registry()
            .placement_view()
            .iter()
            .find(|live| live.agent == agent.id)
            .map(|live| live.runs.script_api)
    };

    world
        .logs
        .until("the agent's stream is live", async || level().is_some())
        .await;

    assert_eq!(level(), Some(u32::from(ScriptApiLevel::NEWEST.get())));
}
