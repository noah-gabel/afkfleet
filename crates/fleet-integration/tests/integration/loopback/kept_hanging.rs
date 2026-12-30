//! A bot whose session hangs for the third time within an hour stops, however
//! often its agent started again in between (Plan.md P18.49): one bot whose
//! agent stops, stops and is killed, and several bots that hang together and
//! end their agent, which exits at its limit of abandoned threads.
//!
//! What stands in for what: a hung session is the fake's, whose ticks stop;
//! a thread the agent can't stop is one of those sessions, counted as
//! fleet-mc's pool counts it ([`Ledger::abandoned`]); the watchdog waits two
//! seconds instead of thirty, for ticks and for packets alike, as it waits
//! equally long for both by default; and the agent's next process is its next
//! run from the same files. The server, the stream, the runtime, the agent's run
//! with its exit, and the file with the notes are the real ones.

use core::time::Duration;

use fleet_api_types::Open;
use fleet_api_types::bots::{BotStateKind, BotStateReason};
use fleet_core::audit::AuditAction;
use fleet_core::bot::{BotState, FailReason};
use fleet_core::id::BotId;
use fleet_core::resilience::RetryPolicy;

use crate::harness::agent::{Agent, RunOptions};
use crate::harness::server::ServerOptions;
use crate::harness::world::World;

const KEPT_HANGING: BotState = BotState::Failed {
    reason: FailReason::ConnectionHung,
};

/// Room for the case's bots, a session that hangs is given up after two
/// seconds, and a bot's second attempt comes only after a case has long ended: what
/// connects a bot again is its agent's next run.
fn options() -> RunOptions {
    RunOptions {
        watchdog: Duration::from_secs(2),
        retry: RetryPolicy::try_new(
            Duration::from_mins(5),
            Duration::from_mins(15),
            Duration::from_mins(5),
        )
        .unwrap(),
        ..RunOptions::capacity(4)
    }
}

/// Waits until `bots` have given their hung sessions up.
async fn given_up(world: &World, bots: &[BotId]) {
    world
        .logs
        .until("the hung sessions are given up", async || {
            bots.iter().all(|&bot| !world.ledger.live(bot))
        })
        .await;
}

/// Waits until `agent` has reported `bot` in a state that meets `condition`.
async fn reported(world: &World, agent: &Agent, bot: BotId, condition: fn(BotState) -> bool) {
    world
        .logs
        .until("the bot's state at the server", async || {
            world
                .held(agent, bot)
                .and_then(|(_, report)| report)
                .is_some_and(|report| condition(report.state))
        })
        .await;
}

#[tokio::test]
async fn a_bot_that_hangs_in_each_run_of_its_agent_stops_at_its_third_hang() {
    let world = World::new(ServerOptions::default()).await;
    let mut agent = world.agent("agent-a").await;
    agent.start(&world.ledger, options());
    let bot = world.owner.bot("AfkBot1").await;
    world.owner.start(bot).await;
    let mut generation = world.online(&agent, bot, 0).await;

    // Twice it hangs, backs off, and its agent is stopped and started.
    for _ in 1..=2 {
        world.ledger.hang(bot);
        reported(&world, &agent, bot, |state| {
            matches!(state, BotState::Backoff { .. })
        })
        .await;
        agent.stop().await;
        agent.start(&world.ledger, options());
        generation = world.online(&agent, bot, generation).await;
    }

    // The third time, its agent is killed before it could tell the server.
    agent.proxy.silence_open();
    world.ledger.hang(bot);
    given_up(&world, &[bot]).await;
    agent.crash(&world.ledger).await;
    assert_eq!(
        world.owner.shown(bot).await.status.reason,
        None,
        "nobody knows it yet"
    );
    let ended = world
        .server
        .entries(&AuditAction::AGENT_DISCONNECT)
        .await
        .len();
    agent.proxy.cut_open();
    world
        .entries(&AuditAction::AGENT_DISCONNECT, ended + 1)
        .await;
    agent.start(&world.ledger, options());

    // The next run knows, says so, and never connects the bot.
    reported(&world, &agent, bot, |state| state == KEPT_HANGING).await;
    let status = world.owner.shown(bot).await.status;
    let state = status.state.as_ref().and_then(Open::known);
    assert_eq!(state, Some(BotStateKind::Failed));
    let reason = status.reason.as_ref().and_then(Open::known);
    assert_eq!(reason, Some(BotStateReason::ConnectionHung));
    assert_eq!(world.ledger.sessions(bot), 3);

    // A reset starts it, with no hang behind it: another one stops nothing.
    world.owner.reset(bot).await;
    world.online(&agent, bot, generation).await;
    world.ledger.hang(bot);
    reported(&world, &agent, bot, |state| {
        matches!(state, BotState::Backoff { .. })
    })
    .await;
    assert_eq!(world.ledger.sessions(bot), 4);
    world.end(vec![agent]).await;
}

#[tokio::test]
async fn bots_that_hang_together_end_their_agent_and_each_stops_at_its_own_third_hang() {
    let world = World::new(ServerOptions::default()).await;
    let mut agent = world.agent("agent-a").await;
    agent.start(&world.ledger, options());
    let mut bots = Vec::new();
    for name in ["AfkBot1", "AfkBot2", "AfkBot3", "AfkBot4"] {
        let bot = world.owner.bot(name).await;
        world.owner.start(bot).await;
        bots.push(bot);
    }
    let [one, two, three, four] = bots[..] else {
        panic!("four bots");
    };
    let mut generation = 0;
    for &bot in &bots {
        generation = world.online(&agent, bot, 0).await;
    }

    // Three threads that can't be stopped are the agent's limit, so it exits
    // each time, and no bot has hung three times yet.
    for hanging in [[one, two, three], [one, two, four]] {
        for bot in hanging {
            world.ledger.hang(bot);
        }
        given_up(&world, &hanging).await;
        agent.reached_its_abandoned_limit().await;
        agent.start(&world.ledger, options());
        let before = generation;
        for &bot in &bots {
            generation = world.online(&agent, bot, before).await;
        }
    }

    // One and two have hung twice, three and four once.
    for bot in [one, two, three] {
        world.ledger.hang(bot);
    }
    given_up(&world, &[one, two, three]).await;
    agent.reached_its_abandoned_limit().await;
    agent.start(&world.ledger, options());
    world.online(&agent, three, generation).await;
    world.online(&agent, four, generation).await;
    for stopped in [one, two] {
        reported(&world, &agent, stopped, |state| state == KEPT_HANGING).await;
        assert_eq!(world.ledger.sessions(stopped), 3, "it connected no more");
    }

    // Three hangs for the third time, four for the second.
    world.ledger.hang(three);
    world.ledger.hang(four);
    reported(&world, &agent, three, |state| state == KEPT_HANGING).await;
    reported(&world, &agent, four, |state| {
        matches!(state, BotState::Backoff { .. })
    })
    .await;
    world.end(vec![agent]).await;
}
