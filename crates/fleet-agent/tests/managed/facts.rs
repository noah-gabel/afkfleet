//! A watch of a bot's live facts on the wire's agent side (Plan.md P18.7;
//! ADR-0063, F1, F3, F5, F8), on paused time: what the server's
//! `WatchFacts` makes the agent send, when it ends, and the outbox's lane
//! for it, behind everything else.

use core::num::{NonZeroU32, NonZeroUsize};
use core::time::Duration;

use chrono::DateTime;
use fleet_agent::managed::conductor::Instruction;
use fleet_agent::managed::credentials::LinkGeneration;
use fleet_agent::managed::outbound::{Outbound, Outbox};
use fleet_core::bot::{BotSnapshot, BotState};
use fleet_core::chat::{IncomingChat, PlayerChatKind};
use fleet_core::id::BotId;
use fleet_core::live::{
    FASTEST, Food, LiveFacts, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, SlotValue,
    Vitals,
};
use fleet_core::mode::HotbarSlot;
use fleet_core::script::menu::{Item, ItemData, Lore};
use fleet_core::value::{AgentCapacity, AgentName, AgentVersion};
use fleet_proto::control::{AgentMessage, BotFacts, FACTS_LEVEL, Hello, ViewSupport, WatchFacts};
use fleet_runtime::{FactsSlot, FactsWatch};
use fleet_testkit::mc::SessionController;
use tokio::time::Instant;
use tokio_stream::StreamExt as _;

use crate::rig::{Rig, assign, bot, secs, spec, spec_on};

const VITALS: [LivePart; 1] = [LivePart::Vitals];

/// Facts of a bot with `food` and an empty inventory.
fn live(food: u8) -> LiveFacts {
    LiveFacts::new()
        .with_vitals(Vitals {
            health: None,
            max_health: None,
            food: Some(Food::try_new(food).unwrap()),
        })
        .with_inventory(HotbarSlot::FIRST, [])
}

/// [`live`] while a chest is open: the armor and the offhand aren't known.
fn beside_a_chest(food: u8) -> LiveFacts {
    let empty = LiveSlot::all().filter(|slot| (9..45).contains(&slot.get()));
    live(food).with_known_slots(
        HotbarSlot::FIRST,
        empty.map(|slot| (slot, SlotValue::Empty)),
    )
}

/// An inventory whose every slot holds an item with as much text as one
/// keeps: many messages.
fn heavy() -> LiveFacts {
    let text = |letters: usize| "a".repeat(letters);
    let item = Item::new(
        "minecraft:paper".parse().unwrap(),
        NonZeroU32::MIN,
        ItemData::new(Vec::new()),
    )
    .named(&text(Item::MAX_NAME))
    .with_lore(vec![text(Lore::MAX_LINE); Lore::MAX_LINES]);
    LiveFacts::new().with_inventory(
        HotbarSlot::FIRST,
        LiveSlot::all().map(|slot| (slot, LiveItem::new(item.clone(), None))),
    )
}

fn watch(n: u8, parts: LiveParts) -> Instruction {
    Instruction::WatchFacts(WatchFacts {
        bot_id: bot(n),
        parts,
    })
}

/// Takes what the streams sent of bot `n`'s facts so far, in order.
fn facts_of(rig: &mut Rig, n: u8) -> Vec<LiveUpdate> {
    let mut of = Vec::new();
    rig.sent.retain(|message| match message {
        AgentMessage::Facts(facts) if facts.bot_id == bot(n) => {
            of.push(facts.update.clone());
            false
        }
        _ => true,
    });
    of
}

/// Lets `time` pass, reading the stream meanwhile as a server does.
async fn pass(rig: &mut Rig, time: Duration) {
    let end = Instant::now() + time;
    while Instant::now() < end {
        tokio::time::sleep(Duration::from_millis(25)).await;
        rig.pump().await;
    }
}

/// A rig whose bot 1 is online and shows `known`.
async fn online(known: LiveFacts) -> (Rig, SessionController) {
    let mut rig = Rig::new();
    rig.hello().await;
    rig.instruct(Instruction::Reconcile(vec![assign(spec(1), None)]))
        .await;
    let session = rig.join(0).await;
    session.show_facts(known);
    (rig, session)
}

// --- The instruction ---

#[tokio::test(start_paused = true)]
async fn a_watched_bots_facts_go_out_whole_and_then_what_changes() {
    let (mut rig, session) = online(live(18)).await;

    rig.instruct(watch(1, LiveParts::ALL)).await;
    let begun = facts_of(&mut rig, 1);
    session.show_facts(live(17));
    pass(&mut rig, secs(1)).await;
    let changed = facts_of(&mut rig, 1);
    pass(&mut rig, secs(5)).await;

    assert_eq!(begun, [live(18).whole(LiveParts::ALL)]);
    assert_eq!(begun[0].forgotten(), LiveParts::of([LivePart::Place]));
    assert_eq!(
        changed,
        [LiveUpdate::default().with_vitals(live(17).vitals().unwrap())]
    );
    assert_eq!(facts_of(&mut rig, 1), [], "nothing changed");
    rig.stop().await;
}

/// The server lost its copy and asks again (F8).
#[tokio::test(start_paused = true)]
async fn the_same_watch_again_is_answered_whole_again() {
    let (mut rig, _session) = online(live(18)).await;
    rig.instruct(watch(1, LiveParts::ALL)).await;
    assert_eq!(facts_of(&mut rig, 1).len(), 1);

    rig.instruct(watch(1, LiveParts::ALL)).await;
    pass(&mut rig, FASTEST).await;

    assert_eq!(facts_of(&mut rig, 1), [live(18).whole(LiveParts::ALL)]);
    rig.stop().await;
}

/// While pieces of the first answer still wait: the second is whole by
/// itself, and nothing of either is forgotten.
#[tokio::test(start_paused = true)]
async fn the_same_watch_again_before_its_answer_went_is_answered_whole_again() {
    let heavy = heavy();
    let (mut rig, _session) = online(heavy.clone()).await;
    let inventory = LiveParts::of([LivePart::Inventory]);
    rig.instruct(watch(1, inventory)).await;
    let begun = facts_of(&mut rig, 1);

    rig.instruct(watch(1, inventory)).await;
    pass(&mut rig, secs(5)).await;
    let answer = facts_of(&mut rig, 1);

    assert_eq!(begun.len(), 1, "the rest of the answer waits");
    assert!(begun[0].slots().count() < LiveSlot::COUNT);
    let slots: usize = answer.iter().map(|piece| piece.slots().count()).sum();
    assert_eq!(slots, LiveSlot::COUNT, "each slot once");
    let mut known = LiveFacts::new();
    for piece in &answer {
        assert_eq!(piece.forgotten(), LiveParts::NONE);
        known.apply(piece);
    }
    assert_eq!(known, heavy);
    rig.stop().await;
}

/// The bot opens a chest and closes it (F4): the wire says of the armor and
/// the offhand alone that they aren't known, and then what they hold.
#[tokio::test(start_paused = true)]
async fn slots_that_stop_being_known_go_out_alone_and_nothing_is_forgotten() {
    let (mut rig, session) = online(live(18)).await;
    rig.instruct(watch(1, LiveParts::ALL)).await;
    assert_eq!(facts_of(&mut rig, 1).len(), 1);

    session.show_facts(beside_a_chest(18));
    pass(&mut rig, secs(1)).await;
    let opened = facts_of(&mut rig, 1);
    session.show_facts(live(18));
    pass(&mut rig, secs(1)).await;
    let closed = facts_of(&mut rig, 1);

    let all_five = |value: SlotValue| {
        [5, 6, 7, 8, 45]
            .into_iter()
            .fold(LiveUpdate::default(), |update, index| {
                update.with_slot(LiveSlot::try_new(index).unwrap(), value.clone())
            })
    };
    assert_eq!(opened, [all_five(SlotValue::NotKnown)]);
    assert_eq!(closed, [all_five(SlotValue::Empty)]);
    rig.stop().await;
}

#[tokio::test(start_paused = true)]
async fn only_the_bot_and_the_parts_the_server_named_are_read_and_sent() {
    let mut rig = Rig::new();
    rig.hello().await;
    rig.instruct(Instruction::Reconcile(vec![
        assign(spec(1), None),
        assign(spec(2), None),
    ]))
    .await;
    let watched = rig.join(0).await;
    let unwatched = rig.join(1).await;
    for session in [&watched, &unwatched] {
        session.show_facts(live(18));
    }
    let vitals = LiveParts::of(VITALS);

    rig.instruct(watch(1, vitals)).await;
    pass(&mut rig, secs(5)).await;

    assert_eq!(facts_of(&mut rig, 1), [live(18).whole(vitals)]);
    assert_eq!(facts_of(&mut rig, 2), []);
    assert_eq!(unwatched.looks(), []);
    assert!(watched.looks().iter().all(|parts| *parts == vitals));
    rig.stop().await;
}

/// An `Unassign` can cross the watch: it's ignored, and the stream goes on.
#[tokio::test(start_paused = true)]
async fn a_watch_of_a_bot_this_agent_doesnt_hold_is_ignored() {
    let (mut rig, _session) = online(live(18)).await;
    rig.instruct(Instruction::Unassign(bot(1))).await;

    rig.instruct(watch(1, LiveParts::ALL)).await;
    rig.instruct(watch(9, LiveParts::ALL)).await;
    pass(&mut rig, secs(3)).await;
    let of_the_removed = facts_of(&mut rig, 1);
    let of_the_unknown = facts_of(&mut rig, 9);
    rig.instruct(Instruction::Assign(assign(spec(2), None)))
        .await;
    rig.join(1).await.show_facts(live(5));
    rig.instruct(watch(2, LiveParts::ALL)).await;
    pass(&mut rig, secs(1)).await;

    assert_eq!(of_the_removed, []);
    assert_eq!(of_the_unknown, []);
    assert!(!rig.outbox.overflowed());
    assert_eq!(facts_of(&mut rig, 2).len(), 1, "the stream goes on");
    rig.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_watch_of_no_part_ends_it_and_is_answered_with_nothing() {
    let (mut rig, session) = online(live(18)).await;
    rig.instruct(watch(1, LiveParts::ALL)).await;
    assert_eq!(facts_of(&mut rig, 1).len(), 1);

    rig.instruct(watch(1, LiveParts::NONE)).await;
    let looks = session.looks().len();
    session.show_facts(live(3));
    pass(&mut rig, secs(5)).await;

    assert_eq!(facts_of(&mut rig, 1), []);
    assert_eq!(session.looks().len(), looks, "nor is the bot read");
    rig.stop().await;
}

/// It doesn't survive an `Unassign` followed by an `Assign` (F8).
#[tokio::test(start_paused = true)]
async fn an_unassignment_ends_a_watch_for_good() {
    let (mut rig, _session) = online(live(18)).await;
    rig.instruct(watch(1, LiveParts::ALL)).await;
    assert_eq!(facts_of(&mut rig, 1).len(), 1);

    rig.instruct(Instruction::Unassign(bot(1))).await;
    pass(&mut rig, secs(2)).await;
    rig.instruct(Instruction::Assign(assign(spec(1), None)))
        .await;
    let next = rig.join(1).await;
    next.show_facts(live(3));
    pass(&mut rig, secs(5)).await;

    assert_eq!(facts_of(&mut rig, 1), []);
    assert_eq!(next.looks(), []);
    rig.stop().await;
}

/// The bot still runs until the fleet takes the removal: nothing of it is
/// told any more.
#[rstest::rstest]
#[case::an_unassignment(Instruction::Unassign(bot(1)))]
#[case::a_reconcile_without_it(Instruction::Reconcile(Vec::new()))]
#[tokio::test(start_paused = true)]
async fn a_bot_taken_away_is_told_of_no_more_however_slow_the_fleet_is(
    #[case] takes_it_away: Instruction,
) {
    let (mut rig, session) = online(live(18)).await;
    rig.instruct(watch(1, LiveParts::ALL)).await;
    assert_eq!(facts_of(&mut rig, 1).len(), 1);
    rig.supervisor_gate.close();

    rig.instruct(takes_it_away).await;
    session.show_facts(live(3));
    pass(&mut rig, secs(3)).await;

    assert!(!session.is_torn_down(), "it still runs");
    assert_eq!(facts_of(&mut rig, 1), []);
    rig.stop().await;
}

/// A watch dies with its stream (F8): the bot isn't even read until the
/// next stream's server asks.
#[tokio::test(start_paused = true)]
async fn a_streams_end_ends_its_watches_and_the_next_stream_starts_with_none() {
    let (mut rig, session) = online(live(18)).await;
    rig.instruct(watch(1, LiveParts::ALL)).await;
    assert_eq!(facts_of(&mut rig, 1).len(), 1);

    rig.end();
    crate::rig::settle().await;
    let looks = session.looks().len();
    session.show_facts(live(3));
    tokio::time::sleep(secs(5)).await;
    let during_the_outage = session.looks().len();
    rig.hello().await;
    rig.instruct(Instruction::Reconcile(vec![assign(spec(1), None)]))
        .await;
    pass(&mut rig, secs(5)).await;
    let unasked = facts_of(&mut rig, 1);
    rig.instruct(watch(1, LiveParts::ALL)).await;

    assert_eq!(during_the_outage, looks);
    assert_eq!(unasked, []);
    assert_eq!(facts_of(&mut rig, 1), [live(3).whole(LiveParts::ALL)]);
    rig.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_watch_of_an_ended_stream_is_dropped() {
    let (mut rig, session) = online(live(18)).await;
    let old = rig.generation();
    rig.hello().await;
    rig.instruct(Instruction::Reconcile(vec![assign(spec(1), None)]))
        .await;

    rig.inbox
        .instruction(old, watch(1, LiveParts::ALL))
        .unwrap();
    pass(&mut rig, secs(3)).await;

    assert_eq!(facts_of(&mut rig, 1), []);
    assert_eq!(session.looks(), []);
    rig.stop().await;
}

/// The bot is this agent's, but the fleet can't run it yet: the server is
/// told that nothing is known, and then what is once it runs.
#[tokio::test(start_paused = true)]
async fn a_watch_of_a_bot_that_waits_to_run_is_answered_now_and_kept_until_it_runs() {
    let (mut rig, _session) = online(live(18)).await;
    // On bot 1's account: it waits for bot 1's removal.
    rig.instruct(Instruction::Assign(assign(spec_on(2, 1), None)))
        .await;

    rig.instruct(watch(2, LiveParts::ALL)).await;
    pass(&mut rig, secs(3)).await;
    let waiting = facts_of(&mut rig, 2);
    rig.instruct(Instruction::Unassign(bot(1))).await;
    pass(&mut rig, secs(2)).await;
    rig.join(1).await.show_facts(live(5));
    pass(&mut rig, secs(2)).await;
    let mut known = LiveFacts::new();
    for update in &facts_of(&mut rig, 2) {
        known.apply(update);
    }

    assert_eq!(waiting, [LiveUpdate::forgetting(LiveParts::ALL)]);
    assert_eq!(known, live(5));
    rig.stop().await;
}

/// What ends a watch that waits for its bot.
#[derive(Debug, Clone, Copy)]
enum Ends {
    Unassigned,
    NoPart,
    TheStream,
}

/// A watch that waits for its bot ends as any other does.
#[rstest::rstest]
#[case::the_bot_is_unassigned(Ends::Unassigned)]
#[case::the_server_wants_no_part_any_more(Ends::NoPart)]
#[case::the_stream_ends(Ends::TheStream)]
#[tokio::test(start_paused = true)]
async fn a_watch_that_waits_for_its_bot_ends_too(#[case] ends: Ends) {
    let (mut rig, _session) = online(live(18)).await;
    rig.instruct(Instruction::Assign(assign(spec_on(2, 1), None)))
        .await;
    rig.instruct(watch(2, LiveParts::ALL)).await;
    let waiting = facts_of(&mut rig, 2);

    match ends {
        Ends::Unassigned => {
            rig.instruct(Instruction::Unassign(bot(2))).await;
        }
        Ends::NoPart => rig.instruct(watch(2, LiveParts::NONE)).await,
        Ends::TheStream => {
            rig.hello().await;
        }
    }
    // Bot 2 may run from here on: bot 1 is gone.
    rig.instruct(Instruction::Reconcile(vec![assign(spec_on(2, 1), None)]))
        .await;
    pass(&mut rig, secs(2)).await;
    let session = rig.join(1).await;
    session.show_facts(live(5));
    pass(&mut rig, secs(5)).await;

    assert_eq!(waiting, [LiveUpdate::forgetting(LiveParts::ALL)]);
    assert_eq!(facts_of(&mut rig, 2), []);
    assert_eq!(session.looks(), []);
    rig.stop().await;
}

/// The fleet is slow: the watch isn't lost.
#[tokio::test(start_paused = true)]
async fn a_watch_the_fleet_was_too_slow_for_is_tried_again() {
    let (mut rig, _session) = online(live(18)).await;
    rig.supervisor_gate.close();

    rig.instruct(watch(1, LiveParts::ALL)).await;
    pass(&mut rig, secs(7)).await;
    let meanwhile = facts_of(&mut rig, 1);
    rig.supervisor_gate.open();
    pass(&mut rig, secs(8)).await;
    let mut known = LiveFacts::new();
    for update in &facts_of(&mut rig, 1) {
        known.apply(update);
    }

    assert_eq!(meanwhile, [LiveUpdate::forgetting(LiveParts::ALL)]);
    assert_eq!(known, live(18));
    rig.stop().await;
}

/// What the lane holds is one bot's facts at most, and what it sends fits
/// the wire (F3).
#[tokio::test(start_paused = true)]
async fn a_heavy_inventory_goes_out_in_messages_that_fit_a_quarter_second_apart() {
    let heavy = heavy();
    let (mut rig, _session) = online(heavy.clone()).await;
    let begun = Instant::now();

    rig.instruct(watch(1, LiveParts::ALL)).await;
    let mut sent = facts_of(&mut rig, 1);
    let at_once = sent.len();
    pass(&mut rig, secs(5)).await;
    sent.extend(facts_of(&mut rig, 1));
    let mut known = LiveFacts::new();
    for piece in &sent {
        assert!(piece.weight() <= LiveUpdate::MAX_WEIGHT);
        known.apply(piece);
    }

    assert_eq!(at_once, 1);
    assert!(sent.len() > 2, "{} pieces", sent.len());
    let most = begun.elapsed().as_millis() / FASTEST.as_millis() + 1;
    assert!(u128::try_from(sent.len()).unwrap() <= most);
    assert_eq!(known, heavy);
    rig.stop().await;
}

// --- The outbox's lane ---

const INTERVAL: Duration = secs(10);

/// An outbox whose stream is reconciled with bots 1 to 4.
async fn reconciled() -> (Outbox, LinkGeneration, Outbound) {
    let (outbox, generation, outbound) = welcomed().await;
    outbox.reconciled(generation, &(1..=4).map(bot).collect());
    (outbox, generation, outbound)
}

/// An outbox whose stream is welcomed, before its reconcile.
async fn welcomed() -> (Outbox, LinkGeneration, Outbound) {
    let outbox = Outbox::new(NonZeroUsize::new(4).unwrap(), NonZeroUsize::new(4).unwrap());
    let (generation, mut outbound) = outbox.open(Hello {
        name: AgentName::try_from("agent-1").unwrap(),
        agent_version: AgentVersion::try_from("0.1.0").unwrap(),
        protocol_version: fleet_proto::PROTOCOL_VERSION,
        capacity: AgentCapacity::try_from(4).unwrap(),
        running: Vec::new(),
        script_api: 1,
        facts: FACTS_LEVEL,
        translator: false,
        views: ViewSupport::NONE,
    });
    let hello = next_within(&mut outbound, secs(1)).await;
    assert!(matches!(hello, Some(AgentMessage::Hello(_))));
    outbox.welcomed(generation, INTERVAL);
    (outbox, generation, outbound)
}

/// The next message within `within`, as the server would read it.
async fn next_within(outbound: &mut Outbound, within: Duration) -> Option<AgentMessage> {
    tokio::time::timeout(within, outbound.next())
        .await
        .ok()
        .flatten()
        .map(|message| AgentMessage::try_from(message).unwrap())
}

/// A watch that has one update to give: a bot without a session.
fn waiting() -> FactsWatch {
    FactsSlot::new().watch(LiveParts::ALL)
}

/// That update, as bot `n`'s message.
fn forgotten(n: u8) -> AgentMessage {
    AgentMessage::Facts(BotFacts {
        bot_id: bot(n),
        update: LiveUpdate::forgetting(LiveParts::ALL),
    })
}

fn status(n: u8) -> BotSnapshot {
    BotSnapshot {
        bot_id: bot(n),
        state: BotState::Stopped,
        since: DateTime::from_timestamp(1_790_000_000, 0).unwrap(),
        last_disconnect: None,
    }
}

fn chat(outbox: &Outbox, of: BotId, text: &str) {
    let at = DateTime::from_timestamp(1_790_000_000, 0).unwrap();
    let line = IncomingChat::player(PlayerChatKind::Chat, "Steve", None, text);
    outbox.received(of, at, line);
}

#[tokio::test(start_paused = true)]
async fn facts_go_after_every_status_and_chat_that_waits() {
    let (outbox, generation, mut outbound) = reconciled().await;
    outbox.watch(generation, bot(1), waiting());
    outbox.watch(generation, bot(2), waiting());
    chat(&outbox, bot(1), "one");
    outbox.status(status(3));

    let one = next_within(&mut outbound, secs(1)).await;
    let two = next_within(&mut outbound, secs(1)).await;
    let three = next_within(&mut outbound, secs(1)).await;
    chat(&outbox, bot(2), "two");
    let four = next_within(&mut outbound, secs(1)).await;
    let five = next_within(&mut outbound, secs(1)).await;

    assert_eq!(one, Some(AgentMessage::Status(status(3))));
    assert!(matches!(two, Some(AgentMessage::Event(_))), "{two:?}");
    assert_eq!(three, Some(forgotten(1)));
    assert!(matches!(four, Some(AgentMessage::Event(_))), "{four:?}");
    assert_eq!(five, Some(forgotten(2)));
}

/// On a slow link one bot whose facts always wait holds up no other's.
#[tokio::test(start_paused = true)]
async fn the_bots_take_turns() {
    let (outbox, generation, mut outbound) = reconciled().await;
    outbox.watch(generation, bot(1), waiting());
    outbox.watch(generation, bot(2), waiting());

    let one = next_within(&mut outbound, secs(1)).await;
    // The link is so slow that bot 1 may go again before the next message.
    outbox.watch(generation, bot(1), waiting());
    tokio::time::sleep(2 * FASTEST).await;
    let two = next_within(&mut outbound, secs(1)).await;
    let three = next_within(&mut outbound, secs(1)).await;

    assert_eq!([one, two, three], [1, 2, 1].map(|n| Some(forgotten(n))));
}

/// F3 counts a bot's messages, whatever watch or slot each came from.
#[tokio::test(start_paused = true)]
async fn a_bots_messages_keep_their_distance_over_its_watches() {
    let (outbox, generation, mut outbound) = reconciled().await;
    outbox.watch(generation, bot(1), waiting());
    let one = next_within(&mut outbound, secs(1)).await;
    let sent = Instant::now();

    outbox.unwatch(bot(1));
    outbox.watch(generation, bot(1), waiting());
    let two = next_within(&mut outbound, secs(1)).await;

    assert_eq!([one, two], [1, 1].map(|n| Some(forgotten(n))));
    assert_eq!(sent.elapsed(), FASTEST);
}

#[tokio::test(start_paused = true)]
async fn a_watch_wakes_the_waiting_stream_and_one_with_nothing_to_tell_lets_the_heartbeat_go() {
    let (outbox, generation, mut outbound) = reconciled().await;
    let reading = tokio::spawn(async move {
        let told = next_within(&mut outbound, secs(1)).await;
        let told_at = Instant::now();
        let then = next_within(&mut outbound, secs(60)).await;
        (told, then, told_at.elapsed())
    });
    crate::rig::settle().await;

    outbox.watch(generation, bot(1), waiting());

    let (told, then, after) = reading.await.unwrap();
    assert_eq!(told, Some(forgotten(1)));
    assert_eq!(then, Some(AgentMessage::Heartbeat));
    assert_eq!(after, INTERVAL);
}

/// The server drops everything but statuses before the reconcile, and only
/// a reconciled stream's bots are watched.
#[tokio::test(start_paused = true)]
async fn a_watch_before_the_reconcile_or_of_another_stream_is_refused() {
    let (outbox, generation, mut outbound) = welcomed().await;

    outbox.watch(generation, bot(1), waiting());
    outbox.reconciled(generation, &(1..=4).map(bot).collect());
    outbox.watch(LinkGeneration::new(7), bot(2), waiting());
    let sent = next_within(&mut outbound, secs(1)).await;
    outbox.watch(generation, bot(3), waiting());

    assert_eq!(sent, None);
    assert_eq!(
        next_within(&mut outbound, secs(1)).await,
        Some(forgotten(3))
    );
}

#[tokio::test(start_paused = true)]
async fn an_ended_watch_leaves_the_lane() {
    let (outbox, generation, mut outbound) = reconciled().await;
    let slot = FactsSlot::new();
    outbox.watch(generation, bot(1), slot.watch(LiveParts::ALL));
    outbox.watch(generation, bot(2), waiting());
    outbox.watch(generation, bot(3), waiting());

    // The runtime ended bot 1's, and the server bot 2's.
    drop(slot.watch(LiveParts::NONE));
    outbox.unwatch(bot(2));
    let sent = next_within(&mut outbound, secs(1)).await;
    let debug = format!("{outbox:?}");

    assert_eq!(sent, Some(forgotten(3)));
    assert!(debug.contains("watches: 1"), "{debug}");
}
