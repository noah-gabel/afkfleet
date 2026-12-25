//! The `watch_facts` command (Plan.md P18.7; ADR-0063, F6): the session's
//! watch of its bots' live facts, against the real server. No agent runs
//! here, so nothing is known of a bot; its `bot_facts` frames cross as every
//! event does (`live.rs`).

use fleet_api_types::accounts::CreateOfflineAccountRequest;
use fleet_api_types::app::CommandErrorCode;
use fleet_api_types::facts::{FactsPart, WATCH_MAX_BOTS, WatchBotRequest, WatchRequest};
use fleet_api_types::{BotId, ErrorCode, SecretText};

use crate::support::{Bridge, Server, assert_no_token, is_api, is_invalid};

/// A bot no test makes, its `n`th.
fn unknown_bot(n: usize) -> BotId {
    format!("01900000-0000-7000-8000-{n:012x}").parse().unwrap()
}

fn watched(bot: BotId, parts: &[FactsPart]) -> WatchBotRequest {
    WatchBotRequest {
        bot_id: bot,
        parts: parts.to_vec(),
    }
}

fn watch(bots: Vec<WatchBotRequest>) -> WatchRequest {
    WatchRequest { bots }
}

#[tokio::test]
async fn without_a_server_a_watch_of_facts_is_no_server() {
    let bridge = Bridge::new();

    let refused = bridge
        .state
        .watch_facts(watch(Vec::new()))
        .await
        .unwrap_err();

    assert_eq!(refused.code, CommandErrorCode::NoServer);
}

#[tokio::test]
async fn a_watch_answers_its_bot_and_a_bot_nobody_may_see_is_404() {
    let server = Server::start().await;
    let (owner, _) = server.owner().await;
    owner
        .state
        .create_offline_account(CreateOfflineAccountRequest {
            name: SecretText::new("AfkBot1".to_owned()),
        })
        .await
        .unwrap();
    let bot = owner.state.bots(None, None).await.unwrap().items[0].id;
    let every = [FactsPart::Vitals, FactsPart::Place, FactsPart::Inventory];

    let answer = owner
        .state
        .watch_facts(watch(vec![watched(bot, &every)]))
        .await
        .unwrap();
    let gone = owner
        .state
        .watch_facts(watch(vec![watched(unknown_bot(11), &every)]))
        .await
        .unwrap_err();

    let named: Vec<BotId> = answer.bots.iter().map(|bot| bot.bot_id).collect();
    assert_eq!(named, [bot]);
    assert!(answer.expires_in > 0);
    assert_no_token(&answer);
    assert!(is_api(&gone, 404, ErrorCode::NotFound), "{gone:?}");
    server.stop().await;
}

#[tokio::test]
async fn a_watch_the_server_would_refuse_never_leaves_the_app() {
    let bridge = Bridge::new();
    let vitals = [FactsPart::Vitals];
    let one = unknown_bot(1);

    let watches = [
        (0..=WATCH_MAX_BOTS)
            .map(|n| watched(unknown_bot(n), &vitals))
            .collect(),
        vec![watched(one, &vitals), watched(one, &vitals)],
        vec![watched(one, &[])],
        vec![watched(one, &[FactsPart::Vitals, FactsPart::Vitals])],
        vec![
            watched(one, &[FactsPart::Inventory]),
            watched(unknown_bot(2), &[FactsPart::Place]),
        ],
    ];

    for bots in watches {
        let refused = bridge.state.watch_facts(watch(bots)).await.unwrap_err();
        assert!(is_invalid(&refused, "bots"), "{refused:?}");
    }
}
