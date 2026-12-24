//! A bot's live facts over the whole path (Plan.md P18.7, group D;
//! ADR-0063, F6, F8): the real server and the real managed agent
//! in-process, the bot on the fake connector, and the Owner watching
//! through fleet-client, with the frames on its own events socket.
//!
//! What the bot's session knows reaches the watcher whole, a change comes
//! as a frame that names only what changed, where the bot stands is for
//! whoever manages it, and a bot that stops is forgotten.

use core::num::NonZeroU32;

use fleet_api_types::accounts::GrantLevel;
use fleet_api_types::error::ErrorCode;
use fleet_api_types::facts::{BotFacts, FactsPart, WatchResponse, WatchStatus};
use fleet_client::ClientError;
use fleet_core::live::{Food, Health, LiveFacts, LiveItem, LiveSlot, MaxHealth, Place, Vitals};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::Position;
use fleet_core::script::menu::{Item, ItemData};

use crate::harness::agent::RunOptions;
use crate::harness::client::Member;
use crate::harness::server::{Limits, ServerOptions};
use crate::harness::world::World;

/// Every part.
const ALL: [FactsPart; 3] = [FactsPart::Vitals, FactsPart::Place, FactsPart::Inventory];
/// What someone with View may watch.
const WITHOUT_PLACE: [FactsPart; 2] = [FactsPart::Vitals, FactsPart::Inventory];
/// The hotbar's first slot, as the inventory screen numbers it.
const HOTBAR: u16 = 36;

/// What the bot's session knows: `health` of 20, 17 food, a place, and a
/// named sword in its hand.
fn known(health: f32) -> LiveFacts {
    let sword = Item::new(
        "minecraft:diamond_sword".parse().unwrap(),
        NonZeroU32::MIN,
        ItemData::new(Vec::new()),
    )
    .named("Sword of AfkBot1");
    LiveFacts::new()
        .with_vitals(Vitals {
            health: Some(Health::try_new(health).unwrap()),
            max_health: Some(MaxHealth::try_new(20.0).unwrap()),
            food: Some(Food::try_new(17).unwrap()),
        })
        .with_place(
            Place::try_new(
                Position::try_new(12.5, 64.0, -300.25).unwrap(),
                90.0,
                0.0,
                "minecraft:overworld".parse().unwrap(),
            )
            .unwrap(),
        )
        .with_inventory(
            HotbarSlot::FIRST,
            [(
                LiveSlot::try_new(HOTBAR).unwrap(),
                LiveItem::new(sword, Some(1561)),
            )],
        )
}

/// The health `facts` name, if they name one.
fn health(facts: &BotFacts) -> Option<f32> {
    facts.vitals.as_ref().and_then(|vitals| vitals.health)
}

/// Whether `forgotten` names `part`.
fn forgets(facts: &BotFacts, part: FactsPart) -> bool {
    facts
        .forgotten
        .iter()
        .any(|forgotten| forgotten.known() == Some(part))
}

/// Asserts that `facts` are everything [`known`] says of a bot with 13.5
/// health: the vitals, the place, the held slot and all 41 slots, none of
/// them unknown, and nothing forgotten.
fn is_whole(facts: &BotFacts) {
    let vitals = facts.vitals.as_ref().expect("the vitals, whole");
    assert_eq!(
        (vitals.health, vitals.max_health, vitals.food),
        (Some(13.5), Some(20.0), Some(17))
    );
    let place = facts.place.as_ref().expect("the place, for its owner");
    assert_eq!((place.x, place.y, place.z), (12.5, 64.0, -300.25));
    assert_eq!(place.dimension.as_str(), "minecraft:overworld");
    assert_eq!(facts.held, Some(0));
    assert_eq!(facts.slots.len(), 41, "every slot is named: {facts:?}");
    for slot in &facts.slots {
        assert!(!slot.unknown, "{slot:?}");
        assert_eq!(slot.item.is_some(), slot.slot == HOTBAR, "{slot:?}");
    }
    let sword = facts
        .slots
        .iter()
        .find(|slot| slot.slot == HOTBAR)
        .expect("the hotbar's first slot");
    assert_eq!(sword.max_durability, Some(1561));
    assert!(facts.forgotten.is_empty(), "{facts:?}");
}

/// Asserts that a watch with `place` was refused as forbidden.
fn is_refused_the_place(answer: Result<WatchResponse, ClientError>) {
    match answer {
        Err(ClientError::Api(failure)) => {
            assert_eq!(failure.status, 403, "{failure:?}");
            assert_eq!(
                failure.code.known(),
                Some(ErrorCode::Forbidden),
                "{failure:?}"
            );
        }
        other => panic!("a viewer was answered where the bot stands: {other:?}"),
    }
}

#[tokio::test]
async fn a_watched_bots_facts_come_whole_then_as_they_change_and_go_when_it_stops() {
    // A second user's registration and logins would spend the address's
    // login limit; the watch's own limit stays the production one.
    let world = World::new(ServerOptions {
        limits: Limits::LoadSetup,
        ..ServerOptions::default()
    })
    .await;
    let mut agent = world.agent("agent-a").await;
    agent.start(&world.ledger, RunOptions::capacity(1));
    let bot = world.owner.bot("AfkBot1").await;
    // Before anyone watches: a first login moves the server's clock on by a
    // code's step, which is as long as a watch lasts.
    let member = Member::join(&world.server, &world.owner, "afkmember").await;
    world.owner.grant(bot, &member.name, GrantLevel::View).await;
    let live = world.owner.live();
    world
        .logs
        .until("the live events socket listening", async || {
            live.refetches() >= 1
        })
        .await;
    world.owner.start(bot).await;
    world.online(&agent, bot, 0).await;
    let session = agent.fake().try_session(0).unwrap();
    session.show_facts(known(13.5));

    // The watch is granted at once; what the agent then tells comes as
    // frames, and the next watch's answer holds it whole.
    let granted = world.owner.watch(bot, &ALL).await.unwrap();
    world
        .logs
        .until("the bot's facts on the socket", async || {
            live.facts(bot)
                .iter()
                .any(|facts| health(facts) == Some(13.5))
        })
        .await;
    let whole = world.owner.watch(bot, &ALL).await.unwrap();

    // A change comes as a frame of its own.
    let before = live.facts(bot).len();
    session.show_facts(known(9.0));
    world
        .logs
        .until("the lower health on the socket", async || {
            live.facts(bot)
                .iter()
                .any(|facts| health(facts) == Some(9.0))
        })
        .await;
    let change = live
        .facts(bot)
        .into_iter()
        .skip(before)
        .find(|facts| health(facts) == Some(9.0))
        .unwrap();

    // Someone with View watches the bot, but never where it stands.
    let refused = member.watch(bot, &ALL).await;
    let viewed = member.watch(bot, &WITHOUT_PLACE).await.unwrap();

    // A bot that stops is forgotten, every part of it.
    let running = live.facts(bot).len();
    world.owner.stop(bot).await;
    let since_the_stop = || {
        live.facts(bot)
            .into_iter()
            .skip(running)
            .collect::<Vec<_>>()
    };
    world
        .logs
        .until("the stopped bot forgotten on the socket", async || {
            ALL.iter()
                .all(|part| since_the_stop().iter().any(|facts| forgets(facts, *part)))
        })
        .await;
    let stopped = since_the_stop();
    live.close().await;

    assert_eq!(granted.bots.len(), 1, "{granted:?}");
    assert_eq!(
        granted.bots[0].status.known(),
        Some(WatchStatus::Watching),
        "{granted:?}"
    );

    is_whole(&whole.bots[0].facts);
    assert!(
        change.slots.is_empty() && change.place.is_none() && change.held.is_none(),
        "a change names only what changed: {change:?}"
    );
    assert!(change.forgotten.is_empty(), "{change:?}");

    is_refused_the_place(refused);
    let seen = &viewed.bots[0].facts;
    assert_eq!(health(seen), Some(9.0), "a second viewer gets it whole");
    assert!(seen.place.is_none(), "{seen:?}");
    assert_eq!(seen.slots.len(), 41, "{seen:?}");

    assert!(
        stopped
            .iter()
            .all(|facts| facts.vitals.is_none() && facts.place.is_none() && facts.slots.is_empty()),
        "nothing is told of a stopped bot: {stopped:?}"
    );
    world.end(vec![agent]).await;
}
