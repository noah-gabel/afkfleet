//! A watched bot's live facts on the socket (Plan.md P18.7; ADR-0063, F6).

use fleet_core::id::{AccountId, BotId, UserId};
use fleet_core::live::{Food, Health, LiveParts, LiveUpdate, Vitals};
use fleet_proto::control::{AgentMessage, BotFacts, ServerMessage, WatchFacts};
use fleet_server::grpc::registry::Verdict;
use fleet_server::ports::store::Store as _;
use serde_json::{Value, json};

use super::super::bots::Stream;
use super::super::support::{Person, Seen, Setup, setup_entry};

/// The watch's route.
pub(super) const WATCH: &str = "/api/v1/events/watch";

/// `health` half hearts and 20 of food.
pub(super) fn vitals(health: f32) -> LiveUpdate {
    LiveUpdate::default().with_vitals(Vitals {
        health: Some(Health::try_new(health).unwrap()),
        max_health: None,
        food: Some(Food::try_new(20).unwrap()),
    })
}

/// A watch's body: each bot with the names of its parts.
pub(super) fn body(bots: &[(BotId, &[&str])]) -> Value {
    let bots: Vec<_> = bots
        .iter()
        .map(|(bot, parts)| json!({ "bot_id": bot.to_string(), "parts": parts }))
        .collect();
    json!({ "bots": bots })
}

impl Setup {
    /// `by`'s session sends the watch `body`.
    pub(super) async fn watch_as(&self, by: &Person, body: Value) -> Seen {
        self.request(axum::http::Method::PUT, WATCH, Some(&by.token), Some(body))
            .await
    }

    /// `by`'s session watches `bots`, which must work.
    pub(super) async fn watch(&self, by: &Person, bots: &[(BotId, &[&str])]) -> Value {
        let seen = self.watch_as(by, body(bots)).await;
        assert_eq!(seen.status, 200, "{}", seen.text);
        seen.body
    }

    /// `user`'s grant on `account` is gone.
    pub(super) async fn revoke(&self, account: AccountId, user: UserId) {
        let mut tx = self.db.write().await.unwrap();
        assert!(tx.grants().delete(account, user).await.unwrap());
        tx.commit(setup_entry()).await.unwrap();
    }

    /// `stream` says `update` of `bot`, as a message on the wire does.
    pub(super) fn tell(&self, stream: &Stream, bot: BotId, update: LiveUpdate) {
        let facts = BotFacts {
            bot_id: bot,
            update,
        };
        let (verdict, _) = self
            .registry
            .admit(&stream.lease, &AgentMessage::Facts(facts.clone()));
        let Verdict::Facts(source) = verdict else {
            panic!("the facts didn't pass: {verdict:?}");
        };
        self.registry.tell_facts(source, facts);
    }
}

/// The watches `stream` was sent since the last look, and nothing else.
pub(super) fn asked(stream: &mut Stream) -> Vec<(BotId, LiveParts)> {
    core::iter::from_fn(|| stream.next())
        .map(|message| match message {
            ServerMessage::WatchFacts(WatchFacts { bot_id, parts }) => (bot_id, parts),
            other => panic!("not a watch: {other:?}"),
        })
        .collect()
}
