//! `PUT /events/watch` (Plan.md P18.7; ADR-0063, F6): the session's watch of
//! live facts, against the in-process server. No agent runs here, so
//! nothing is known of any bot; what a watch answers once one tells facts is
//! tested in fleet-server's `events` tests, and the refusals' codes over the
//! scripted transport in `session.rs`.

use fleet_api_types::facts::{
    BotFacts, FactsPart, WATCH_LEASE_SECS, WatchBotRequest, WatchRequest, WatchStatus,
};
use fleet_api_types::{BotId, ErrorCode};

use crate::bots::bot_of;
use crate::support::{Server, is_api};

/// A watch of `bots`, each with every part a page of a bot shows.
fn watch(bots: &[BotId]) -> WatchRequest {
    WatchRequest {
        bots: bots
            .iter()
            .map(|bot| WatchBotRequest {
                bot_id: *bot,
                parts: vec![FactsPart::Vitals, FactsPart::Place, FactsPart::Inventory],
            })
            .collect(),
    }
}

#[tokio::test]
async fn a_watch_answers_the_callers_own_bot_and_an_empty_one_ends_it() {
    let server = Server::start().await;
    let (owner, _, _) = server.owner().await;
    let (alice, _) = server.member(&owner, "alice").await;
    let (_, bot) = bot_of(&alice, "AfkBot1").await;

    let watched = alice.watch_facts(&watch(&[bot])).await.unwrap();
    let ended = alice.watch_facts(&watch(&[])).await.unwrap();

    assert!((1..=WATCH_LEASE_SECS).contains(&watched.expires_in));
    let [answer] = watched.bots.as_slice() else {
        panic!("not one bot: {watched:?}");
    };
    assert_eq!(answer.bot_id, bot);
    assert_eq!(answer.status.known(), Some(WatchStatus::Watching));
    let known = BotFacts {
        forgotten: Vec::new(),
        ..answer.facts.clone()
    };
    assert_eq!(known, BotFacts::default(), "nothing is known of it yet");
    assert_eq!(ended.bots, []);
    server.stop().await;
}

#[tokio::test]
async fn a_watch_that_names_another_members_bot_is_404() {
    let server = Server::start().await;
    let (owner, _, _) = server.owner().await;
    let (alice, _) = server.member(&owner, "alice").await;
    let (bob, _) = server.member(&owner, "bob").await;
    let (_, bot) = bot_of(&alice, "AfkBot1").await;

    let own = alice.watch_facts(&watch(&[bot])).await;
    let refused = bob.watch_facts(&watch(&[bot])).await.unwrap_err();

    assert!(own.is_ok(), "{own:?}");
    assert!(is_api(&refused, 404, ErrorCode::NotFound), "{refused:?}");
    server.stop().await;
}
