//! A standalone agent and its bots' live facts (Plan.md P18.7; ADR-0063):
//! no server asks for them, so none are read.

use fleet_core::live::LiveFacts;
use fleet_core::mode::HotbarSlot;

use crate::harness::{Agent, advance, afk, secs};

#[tokio::test(start_paused = true)]
async fn a_standalone_agent_never_reads_its_bots_live_facts() {
    let agent = Agent::start(afk(&["AfkBot1", "AfkBot2"])).await;
    agent.join(2).await;
    let sessions = [agent.session(0).await, agent.session(1).await];
    for session in &sessions {
        session.show_facts(LiveFacts::new().with_inventory(HotbarSlot::FIRST, []));
    }

    for _ in 0..10 {
        advance(secs(3)).await;
    }

    for session in &sessions {
        assert_eq!(session.looks(), []);
    }
}
