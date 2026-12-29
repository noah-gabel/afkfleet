//! Every game action, the respawn, a chat command and a full chat burst have
//! their effect on a real server, checked through RCON (Plan.md P3.6, P3.9,
//! P11.3; ADR-0008 §8, ADR-0011, ADR-0020).
//!
//! The server keeps no state for an arm swing, so a second bot, the watcher,
//! counts the swing animations it receives, through a test-only system that
//! the `fault-injection` hook adds to its App. The same hook counts when the
//! bot's client loads, which the respawn step's dimension change waits
//! for.
//!
//! The drop, the swap of the hands and the drop of a stack are player
//! actions whose numbers 26.4 moved, so each is checked by what only the
//! right number does (P17.11). The idle kick has a scenario of its own: a
//! bot that only swings stays online past the server's idle timeout, which
//! takes a minute of real time.
//!
//! A step whose check never passes says more than the last RCON answer: what
//! the server and the session have of the bot, and what the bot's App sent and
//! heard around the step (`witness`). A step that failed once in eleven runs
//! couldn't be explained without it (Plan.md P18.37).

use core::fmt::Write as _;
use core::time::Duration;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use azalea::app::Update;
use azalea::ecs::lifecycle::Add;
use azalea::ecs::message::MessageReader;
use azalea::ecs::observer::On;
use azalea::entity::HasClientLoaded;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::ClientboundGamePacket;
use azalea::protocol::packets::game::s_interact::InteractionHand;
use fleet_core::chat::{ChatKind, ChatRate};
use fleet_core::disconnect::{DisconnectReason, TranslationKey};
use fleet_core::id::BotId;
use fleet_core::mc::{SessionEvent, SessionEvents, SessionHandle};
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::net::TargetPolicy;
use fleet_core::script::{Input, Key};
use fleet_mc::{AzaleaConnector, McConfig, McEvents, McSession};
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::checks::{data_floats, looks, never_answered, score, ticks_pass};
use crate::harness::{Mode, Server, WITHIN, bot, connect, is_chat, offline, wait_for, within};
use crate::witness::{Witness, or_nothing};

const NAME: &str = "AfkBot1";
const WATCHER: &str = "AfkBot2";

/// The bot under test, its server, the swings its watcher has seen, and how
/// often the bot told the server it has loaded.
struct Scene {
    server: Server,
    session: McSession,
    /// Behind a lock only for a failure's message, which reads what the session
    /// has sent and no step took yet.
    events: Mutex<McEvents>,
    swings: Arc<AtomicUsize>,
    loads: Arc<AtomicUsize>,
    witness: Witness,
}

impl Scene {
    async fn perform(&self, action: GameAction) {
        self.witness.note(format!("the test asks for {action:?}"));
        let done = within("an action", self.session.perform(action)).await;
        self.witness.note(format!("the session answers {done:?}"));
        assert_eq!(done, Ok(()), "{action:?}");
    }

    /// `Server::eventually`, with what's known of the bot in a failure's
    /// message.
    async fn eventually(&self, what: &str, command: &str, check: impl Fn(&str) -> bool) -> String {
        self.witness.note(format!("the test waits for {what}"));
        match self.server.answers(command, check).await {
            Ok(output) => {
                self.witness.note(format!("the test saw {what}"));
                output
            }
            Err(last) => self.fails(&never_answered(what, command, &last)).await,
        }
    }

    /// `within`, with what's known of the bot in a failure's message.
    async fn within<F: Future>(&self, what: &str, future: F) -> F::Output {
        match tokio::time::timeout(WITHIN, future).await {
            Ok(output) => output,
            Err(_elapsed) => {
                self.fails(&format!("{what} didn't happen within {WITHIN:?}"))
                    .await
            }
        }
    }

    /// Fails the test with `message` and everything known of the bot. The
    /// message goes out first by itself: nothing asked for after it can hide
    /// it.
    async fn fails(&self, message: &str) -> ! {
        eprintln!("{message}");
        let wire = self.witness.told();
        let mut facts = String::new();
        // What the server has of the bot's keys, of its pose and of where it is.
        // It answers a test with nothing for "no" and for a player who's gone
        // alike, so `list` comes first.
        let asks = |predicate: &str| {
            format!(
                "execute as {NAME} if predicate {{type:\"minecraft:entity_properties\",entity:\"this\",predicate:{{{predicate}}}}}"
            )
        };
        for command in [
            "list".to_owned(),
            asks("\"minecraft:type_specific/player\":{input:{sneak:true}}"),
            asks("\"minecraft:type_specific/player\":{input:{jump:true}}"),
            asks("flags:{is_sneaking:true}"),
            asks("flags:{is_on_ground:true}"),
            asks("flags:{is_swimming:true}"),
            format!("data get entity {NAME}"),
        ] {
            let answer = or_nothing(self.server.rcon(&command)).await;
            writeln!(facts, "`{command}`: {answer:?}").unwrap();
        }
        let alive = self.session.liveness();
        let now = std::time::Instant::now();
        let seen = or_nothing(async { format!("{:?}", self.session.observe().await.map(drop)) });
        let seen = seen.await;
        let unread = or_nothing(self.unread_events()).await;
        let log = or_nothing(self.server.log()).await;
        // RCON's own lines, two for every command, would push all else out.
        let log: Vec<&str> = (log.lines())
            .filter(|line| !line.contains("Thread RCON Client"))
            .collect();
        let tail = log.get(log.len().saturating_sub(40)..).unwrap_or_default();
        panic!(
            "{message}\n\nThe server says:\n{facts}\nThe session's last tick was {:?} ago, its last packet {:?} ago; to observe answers {seen}; its unread events: {unread}\n\nThe bot's App:\n{wire}\nThe end of the server's log:\n{}",
            now.saturating_duration_since(alive.last_tick),
            now.saturating_duration_since(alive.last_packet),
            tail.join("\n"),
        );
    }

    /// What the session has sent and no step took: up to half a second
    /// without one, or its end.
    async fn unread_events(&self) -> String {
        let mut events = self.events.lock().await;
        let mut unread = Vec::new();
        while let Ok(event) = tokio::time::timeout(Duration::from_millis(500), events.next()).await
        {
            let Some(event) = event else {
                return format!("{unread:?}, then its end");
            };
            unread.push(event);
        }
        format!("{unread:?}")
    }

    async fn look(&self, yaw: f32, pitch: f32) {
        self.perform(GameAction::Look { yaw, pitch }).await;
    }

    async fn select(&self, slot: u8) {
        let slot = HotbarSlot::try_from(slot).unwrap();
        self.perform(GameAction::SelectHotbarSlot { slot }).await;
    }

    /// Waits until the server sees the bot looking at `yaw` and `pitch`.
    async fn sees_rotation(&self, yaw: f32, pitch: f32) {
        self.eventually(
            &format!("{NAME} looking at ({yaw}, {pitch})"),
            &format!("data get entity {NAME} Rotation"),
            looks(yaw, pitch),
        )
        .await;
    }

    /// Waits until the bot's score for `objective` is at least 1.
    async fn scored(&self, what: &str, objective: &str) {
        self.eventually(
            what,
            &format!("scoreboard players get {NAME} {objective}"),
            |output| score(output) >= Some(1),
        )
        .await;
    }

    /// The health of the one entity `selector` names.
    async fn health(&self, selector: &str) -> Vec<f32> {
        data_floats(
            &self
                .server
                .rcon(&format!("data get entity {selector} Health"))
                .await,
        )
    }

    /// Kills the bot through RCON until its `Died` comes: a respawned
    /// player takes no damage until the server has its `PlayerLoaded`,
    /// which may still be on its way (found in group E). Each try waits at
    /// most 5 s, and there are at most 12.
    async fn kill(&mut self, what: &str) {
        for _ in 0..12 {
            self.server.rcon(&format!("kill {NAME}")).await;
            let died = tokio::time::timeout(Duration::from_secs(5), async {
                while let Some(event) = self.events.get_mut().next().await {
                    if event == SessionEvent::Died {
                        return true;
                    }
                }
                false
            })
            .await;
            match died {
                Ok(true) => return,
                Ok(false) => panic!("the session ended before {what}"),
                Err(_elapsed) => {}
            }
        }
        panic!("{what} didn't happen after 12 kills");
    }

    /// Asks for a respawn and waits for the server's confirmation, after
    /// which no other lifecycle event follows: no second `Respawned`, and no
    /// `Died` from the old life (PR #65's review).
    async fn respawned(&mut self, what: &str) {
        assert_eq!(within("a respawn", self.session.respawn()).await, Ok(()));
        wait_for(self.events.get_mut(), what, |event| {
            *event == SessionEvent::Respawned
        })
        .await;
        let after = self.ready_lifecycle_events().await;
        assert_eq!(after, [], "after {what}");
    }

    /// The lifecycle events queued now: those that come within half a
    /// second, chat left out.
    async fn ready_lifecycle_events(&mut self) -> Vec<SessionEvent> {
        let mut lifecycle = Vec::new();
        while let Ok(Some(event)) =
            tokio::time::timeout(Duration::from_millis(500), self.events.get_mut().next()).await
        {
            if !matches!(event, SessionEvent::Chat(_)) {
                lifecycle.push(event);
            }
        }
        lifecycle
    }
}

/// An App hook that counts in `loads` each time `tested` tells the server
/// it has loaded, lets `witness` record its App, and makes `watcher` count
/// the main-hand swings it sees: 26.4 shows them with
/// `ClientboundSwingAnimation`, where 26.1 sent a `ClientboundAnimate`.
fn watch_the_scene(
    tested: BotId,
    loads: &Arc<AtomicUsize>,
    witness: &Witness,
    watcher: BotId,
    swings: &Arc<AtomicUsize>,
) -> impl Fn(BotId, &mut azalea::app::App) + Send + Sync + 'static {
    let loads = Arc::clone(loads);
    let swings = Arc::clone(swings);
    let witness = witness.clone();
    move |bot_id, app| {
        if bot_id == tested {
            witness.watch(app);
            // azalea adds `HasClientLoaded` when it sends `PlayerLoaded`, and
            // removes it on a respawn.
            let loads = Arc::clone(&loads);
            app.add_observer(move |_: On<Add<HasClientLoaded>>| {
                loads.fetch_add(1, Ordering::SeqCst);
            });
        }
        if bot_id != watcher {
            return;
        }
        let swings = Arc::clone(&swings);
        app.add_systems(
            Update,
            move |mut packets: MessageReader<ReceiveGamePacketEvent>| {
                for received in packets.read() {
                    if let ClientboundGamePacket::SwingAnimation(swing) = &*received.packet
                        && swing.hand == InteractionHand::MainHand
                    {
                        swings.fetch_add(1, Ordering::SeqCst);
                    }
                }
            },
        );
    }
}

/// Look, then turn: the yaw wraps past 180, and the pitch stops at 90.
async fn look_and_turn(scene: &Scene) {
    scene.look(90.0, 30.0).await;
    scene.sees_rotation(90.0, 30.0).await;
    scene
        .perform(GameAction::Turn {
            yaw: 100.0,
            pitch: 80.0,
        })
        .await;
    scene.sees_rotation(-170.0, 90.0).await;
}

async fn jump(scene: &Scene) {
    scene.perform(GameAction::Jump).await;
    scene.scored("a jump", "jumps").await;
}

/// Sneak, then stop. A test that fails answers nothing over RCON, so both
/// checks look for "Test passed": `if` the bot sneaks, then `unless` it does.
/// 26.4 names a predicate's kind `type`, where 26.1 said `condition`.
async fn sneak(scene: &Scene) {
    let sneaking = |condition: &str| {
        format!(
            "execute as {NAME} {condition} predicate {{type:\"minecraft:entity_properties\",entity:\"this\",predicate:{{flags:{{is_sneaking:true}}}}}}"
        )
    };
    scene.perform(GameAction::Sneak { on: true }).await;
    scene
        .eventually("sneaking", &sneaking("if"), |output| {
            output == "Test passed"
        })
        .await;
    scene.perform(GameAction::Sneak { on: false }).await;
    scene
        .eventually("no longer sneaking", &sneaking("unless"), |output| {
            output == "Test passed"
        })
        .await;
}

/// Swing the arm, which reaches a 26.4 server as a `ServerboundPunch`: the
/// watcher sees the swing's animation.
async fn swing(scene: &Scene) {
    let before = scene.swings.load(Ordering::SeqCst);
    scene.perform(GameAction::SwingArm).await;
    scene
        .within("the watcher seeing the swing", async {
            while scene.swings.load(Ordering::SeqCst) <= before {
                tokio::task::yield_now().await;
            }
        })
        .await;
}

/// Select a slot, then use what it holds: a snowball, thrown at the sky
/// (looking at a block would make it a block click).
async fn select_and_use(scene: &Scene) {
    scene.select(3).await;
    scene
        .eventually(
            "slot 3 selected",
            &format!("data get entity {NAME} SelectedItemSlot"),
            |output| data_floats(output) == [3.0],
        )
        .await;
    scene
        .server
        .rcon(&format!(
            "item replace entity {NAME} hotbar.3 with minecraft:snowball 16"
        ))
        .await;
    scene.look(0.0, -60.0).await;
    ticks_pass(&scene.session, 3).await;
    scene.perform(GameAction::UseItem).await;
    scene.scored("a thrown snowball", "snowballs").await;
}

/// The bot's `bows` score: how many arrows it has shot. An unset score is 0.
async fn arrows_shot(scene: &Scene) -> i64 {
    let output = scene
        .server
        .rcon(&format!("scoreboard players get {NAME} bows"))
        .await;
    score(&output).unwrap_or(0)
}

/// Hold the use button with a bow, at the sky (Plan.md P3.9; ADR-0011).
///
/// First, hold and let go right away: the release cancels the use azalea
/// hasn't sent yet, so nothing is left drawn, and a later release shoots
/// nothing. Then hold for a full draw: nothing is shot while the bot holds,
/// one arrow when it lets go. Last, from another slot, select the bow's slot
/// and hold in the same tick: the hold still draws, and the release shoots
/// one more arrow. The bow is only the instrument.
///
/// azalea doesn't move projectiles between the server's position updates,
/// so for a while after a throw or a shot, the bot's own picture shows the
/// projectile right in front of it, and a use clicks that entity instead
/// (found in P3.9). So the step clears them first and runs the back-to-back
/// check before any arrow exists.
async fn hold_use(scene: &Scene) {
    for command in [
        "kill @e[type=minecraft:snowball]".to_owned(),
        format!("item replace entity {NAME} hotbar.4 with minecraft:bow"),
        format!("item replace entity {NAME} inventory.0 with minecraft:arrow 16"),
    ] {
        scene.server.rcon(&command).await;
    }
    scene.select(4).await;
    scene.look(0.0, -60.0).await;
    ticks_pass(&scene.session, 3).await;

    scene.perform(GameAction::HoldUse { on: true }).await;
    scene.perform(GameAction::HoldUse { on: false }).await;
    // A bow at full draw takes 20 ticks.
    ticks_pass(&scene.session, 25).await;
    // Had the hold survived, the bow would be drawn now, and this would
    // shoot it.
    scene.perform(GameAction::HoldUse { on: false }).await;
    ticks_pass(&scene.session, 10).await;
    assert_eq!(
        arrows_shot(scene).await,
        0,
        "on, then off right away, left the bow drawn"
    );

    scene.perform(GameAction::HoldUse { on: true }).await;
    ticks_pass(&scene.session, 25).await;
    assert_eq!(arrows_shot(scene).await, 0, "an arrow was shot while held");
    scene.perform(GameAction::HoldUse { on: false }).await;
    scene
        .eventually(
            "the arrow shot on the release",
            &format!("scoreboard players get {NAME} bows"),
            |output| score(output) == Some(1),
        )
        .await;
    scene
        .eventually(
            "the shot arrow",
            "execute if entity @e[type=minecraft:arrow]",
            // A selector's test also answers the count: "Test passed. Count: 1".
            |output| output.starts_with("Test passed"),
        )
        .await;
    scene.server.rcon("kill @e[type=minecraft:arrow]").await;

    // A slot change and a hold in the same tick, as an at-start "select a
    // slot, then hold" runs on every join. The server must see the new slot
    // before the use: a use with the old slot uses its item, and a slot change
    // after the use ends the hold.
    scene.select(0).await;
    scene
        .eventually(
            "slot 0 selected",
            &format!("data get entity {NAME} SelectedItemSlot"),
            |output| data_floats(output) == [0.0],
        )
        .await;
    // Also lets the arrow's removal reach the bot.
    ticks_pass(&scene.session, 3).await;
    scene.select(4).await;
    scene.perform(GameAction::HoldUse { on: true }).await;
    ticks_pass(&scene.session, 25).await;
    assert_eq!(
        arrows_shot(scene).await,
        1,
        "an arrow was shot while held after the slot change"
    );
    scene.perform(GameAction::HoldUse { on: false }).await;
    scene
        .eventually(
            "the arrow shot after a slot change and a hold in the same tick",
            &format!("scoreboard players get {NAME} bows"),
            |output| score(output) == Some(2),
        )
        .await;
    scene.server.rcon("kill @e[type=minecraft:arrow]").await;
}

/// Attack with an empty hand: a pig 6 blocks east is out of reach, one 2
/// blocks south isn't. The bot's target updates a tick after it looks.
async fn attack(scene: &Scene) {
    scene.select(0).await;
    for pig in [
        "0.5 -60 2.5 {NoAI:1b,Tags:[\"near\"]}",
        "6.5 -60 0.5 {NoAI:1b,Tags:[\"far\"]}",
    ] {
        scene
            .server
            .rcon(&format!("summon minecraft:pig {pig}"))
            .await;
    }
    for (yaw, pitch) in [(-90.0, 11.0), (0.0, 30.0)] {
        scene.look(yaw, pitch).await;
        ticks_pass(&scene.session, 3).await;
        scene.perform(GameAction::AttackFacingEntity).await;
    }
    scene
        .eventually(
            "the near pig hurt",
            "data get entity @e[type=minecraft:pig,tag=near,limit=1] Health",
            |output| matches!(data_floats(output).as_slice(), [health] if *health < 10.0),
        )
        .await;
    assert_eq!(
        scene.health("@e[type=minecraft:pig,tag=far,limit=1]").await,
        [10.0],
        "the pig out of reach was hit"
    );
    // The server accepted the hand-written attack packet: the bot is still
    // connected and acting.
    ticks_pass(&scene.session, 3).await;
    scene.perform(GameAction::Jump).await;
}

/// Whether an `execute if` or `execute unless` test passed. A test that
/// fails answers nothing over RCON; one that counts adds the count.
fn passed(output: &str) -> bool {
    output.starts_with("Test passed")
}

/// RCON's test of whether the bot holds `item` in `hand` (`mainhand` or
/// `offhand`).
fn holds(hand: &str, item: &str) -> String {
    format!("execute if items entity {NAME} weapon.{hand} minecraft:{item}")
}

/// Drop one stick, swap the hands, then drop the main hand's stack: three
/// player actions whose numbers 26.4 moved (P17.11). Each check would see
/// a wrong number on the wire, since each wrong one does something else:
///
/// - The drop as "drop the stack" (4) empties the hand, as "swap" (8) puts
///   the apples in it, and as anything else leaves five sticks: only 5
///   leaves four.
/// - The swap as azalea's 7 (26.4's "cancel the use") or as 9 ("stab")
///   leaves the sticks in the main hand: only 8 swaps.
/// - The stack's drop as "drop one" (5) leaves two apples, and as "swap"
///   (8) puts the sticks back: only 4 empties the main hand and leaves the
///   sticks in the other, with all three apples on the ground.
///
/// The bot looks a little up, so what it throws lands some 3 blocks
/// ahead, out of the reach it picks items up from.
async fn drop_and_swap(scene: &Scene) {
    for command in [
        "kill @e[type=minecraft:item]".to_owned(),
        format!("item replace entity {NAME} weapon.mainhand with minecraft:stick 5"),
        format!("item replace entity {NAME} weapon.offhand with minecraft:apple 3"),
    ] {
        scene.server.rcon(&command).await;
    }
    scene.look(0.0, -30.0).await;
    let count_in_hand = format!("data get entity {NAME} SelectedItem.count");

    scene.perform(GameAction::Tap(Input::Key(Key::Drop))).await;
    scene
        .eventually("one stick dropped", &count_in_hand, |output| {
            data_floats(output) == [4.0]
        })
        .await;
    assert!(passed(
        &scene.server.rcon(&holds("mainhand", "stick")).await
    ));

    scene
        .perform(GameAction::Tap(Input::Key(Key::SwapOffhand)))
        .await;
    scene
        .eventually(
            "the apples in the main hand",
            &holds("mainhand", "apple"),
            passed,
        )
        .await;
    assert_eq!(data_floats(&scene.server.rcon(&count_in_hand).await), [3.0]);
    assert!(
        passed(&scene.server.rcon(&holds("offhand", "stick")).await),
        "the sticks went to the off hand"
    );

    scene
        .perform(GameAction::Tap(Input::Key(Key::DropStack)))
        .await;
    scene
        .eventually(
            "the main hand emptied",
            &format!("execute unless items entity {NAME} weapon.mainhand *"),
            passed,
        )
        .await;
    assert!(
        passed(&scene.server.rcon(&holds("offhand", "stick")).await),
        "the off hand kept its sticks"
    );
    scene
        .eventually(
            "the three apples on the ground, in one stack",
            "execute if entity @e[type=minecraft:item,nbt={Item:{id:\"minecraft:apple\",count:3}}]",
            passed,
        )
        .await;
    scene.server.rcon("kill @e[type=minecraft:item]").await;
}

/// A chat command, echoed as the bot's emote.
async fn chat_command(scene: &mut Scene) {
    let sent = scene
        .session
        .send_chat("/me waves".parse().unwrap(), None)
        .await;
    assert_eq!(sent, Ok(()));
    wait_for(scene.events.get_mut(), "the emote", |event| {
        is_chat(event, ChatKind::Emote, Some(NAME), "waves")
    })
    .await;
}

/// A full chat burst, `ChatRate::MAX_BURST` messages sent back to back, is
/// never kicked for spam: vanilla's chat throttle adds 20 a message and kicks
/// at 200, so 10 in one tick are (the user's choice of 8, ADR-0020, U2).
/// Every message echoes, and the session never ends `disconnect.spam`.
async fn chat_burst(scene: &mut Scene) {
    let texts: Vec<String> = (1..=ChatRate::MAX_BURST)
        .map(|n| format!("burst message {n}"))
        .collect();
    for text in &texts {
        assert_eq!(
            scene.session.send_chat(text.parse().unwrap(), None).await,
            Ok(())
        );
    }
    let mut waiting: Vec<&str> = texts.iter().map(String::as_str).collect();
    let events = scene.events.get_mut();
    within("every burst message's echo", async {
        while !waiting.is_empty() {
            match events.next().await {
                Some(SessionEvent::Disconnected(DisconnectReason::Kicked(kick)))
                    if kick.key().map(TranslationKey::as_str) == Some(SPAM_KICK) =>
                {
                    panic!(
                        "a full burst of {} was kicked for spam",
                        ChatRate::MAX_BURST
                    );
                }
                Some(event) => {
                    waiting.retain(|text| !is_chat(&event, ChatKind::Chat, Some(NAME), text));
                }
                None => panic!(
                    "the session ended during the burst; {} echoes missing",
                    waiting.len()
                ),
            }
        }
    })
    .await;
}

/// The translation key of vanilla's kick for chat spam.
const SPAM_KICK: &str = "disconnect.spam";

/// Respawn: `Respawned` comes once the server respawned the bot and its
/// client loaded, at full health, and the next death is reported again. A
/// dimension change gives neither `Respawned` nor `Died`: it's a world
/// change, reported as one since Phase 15 (ADR-0042, G6). A death there
/// respawns as any other, with no world change of its own (ADR-0020, S22,
/// S26).
async fn respawn(scene: &mut Scene) {
    scene.kill("the first death").await;
    scene.respawned("the first respawn").await;
    scene
        .eventually(
            "full health after the respawn",
            &format!("data get entity {NAME} Health"),
            |output| data_floats(output) == [20.0],
        )
        .await;
    scene.kill("the second death").await;
    scene.respawned("the second respawn").await;

    let loads = scene.loads.load(Ordering::SeqCst);
    scene
        .server
        .rcon(&format!(
            "execute in minecraft:the_nether run tp {NAME} 0.5 129 0.5"
        ))
        .await;
    scene
        .within("the bot loading in the nether", async {
            while scene.loads.load(Ordering::SeqCst) <= loads {
                tokio::task::yield_now().await;
            }
        })
        .await;
    // The watch tells the bridge in the same frame as the load, so a
    // `Respawned` for it would be queued by now. What comes is the world
    // change, once the bot is placed there.
    let lifecycle = scene.ready_lifecycle_events().await;
    assert_eq!(
        lifecycle,
        [SessionEvent::WorldChanged],
        "the dimension change"
    );

    scene.kill("the death in the nether").await;
    scene.respawned("the respawn from the nether").await;
}

#[tokio::test]
async fn slow_actions_scenario() {
    let server = Server::start(Mode::Offline).await;
    let swings = Arc::new(AtomicUsize::new(0));
    let loads = Arc::new(AtomicUsize::new(0));
    let witness = Witness::new();
    // The container is published on 127.0.0.1, which only the offline
    // scenario checks (ADR-0019, S69).
    let connector = AzaleaConnector::new(&McConfig::default())
        .with_targets(TargetPolicy::Unchecked)
        .with_app_hook(watch_the_scene(bot(1), &loads, &witness, bot(2), &swings));
    let (session, mut events) = connect(&connector, &server, bot(1), offline(NAME)).await;
    wait_for(&mut events, "the bot's join", |event| {
        *event == SessionEvent::Joined
    })
    .await;
    let (watcher, mut watcher_events) =
        connect(&connector, &server, bot(2), offline(WATCHER)).await;
    wait_for(&mut watcher_events, "the watcher's join", |event| {
        *event == SessionEvent::Joined
    })
    .await;
    // The bot faces south on open ground; the watcher stands behind it.
    server.rcon(&format!("tp {NAME} 0.5 -60 0.5 0 0")).await;
    server.rcon(&format!("tp {WATCHER} 0.5 -60 -2.5 0 0")).await;
    for objective in [
        "jumps minecraft.custom:minecraft.jump",
        "snowballs minecraft.used:minecraft.snowball",
        "bows minecraft.used:minecraft.bow",
    ] {
        server
            .rcon(&format!("scoreboard objectives add {objective}"))
            .await;
    }
    let mut scene = Scene {
        server,
        session,
        events: Mutex::new(events),
        swings,
        loads,
        witness,
    };

    look_and_turn(&scene).await;
    jump(&scene).await;
    sneak(&scene).await;
    swing(&scene).await;
    select_and_use(&scene).await;
    hold_use(&scene).await;
    attack(&scene).await;
    drop_and_swap(&scene).await;
    chat_command(&mut scene).await;
    respawn(&mut scene).await;
    chat_burst(&mut scene).await;

    within("the teardown", scene.session.disconnect()).await;
    within("the watcher's teardown", watcher.disconnect()).await;
    assert_eq!(connector.pool().live_threads(), 0);
}

/// The translation key of vanilla's kick for idling.
const IDLE_KICK: &str = "multiplayer.disconnect.idling";

/// Watches a session's events until `until`: it must not end before then.
async fn stays_online(events: &mut McEvents, until: Instant, what: &str) {
    loop {
        match tokio::time::timeout_at(until, events.next()).await {
            Err(_elapsed) => return,
            Ok(Some(SessionEvent::Disconnected(reason))) => {
                panic!("{what}: the session was disconnected: {reason:?}")
            }
            Ok(Some(_)) => {}
            Ok(None) => panic!("{what}: the session ended"),
        }
    }
}

/// A bot that only swings its arm stays online past the server's idle
/// timeout (ADR-0008 §8): 26.4 sends a swing as a `ServerboundPunch`, and
/// the server must count it as the player's action (P17.11). The timeout
/// is set to 1 minute, the shortest there is, and the bot swings every 20 s
/// for 75 s. A second bot that does nothing is kicked for idling meanwhile:
/// the timeout is on, and standing still resets nothing.
///
/// It waits on real time, about 75 s, which `testing.md` otherwise rules
/// out: the server's idle clock is the container's wall clock, and its
/// shortest timeout is a minute. No sleep: each wait reads the swinging
/// bot's events up to the next swing, and fails at once if it ends.
#[tokio::test]
async fn slow_swinging_keeps_a_bot_from_the_idle_kick() {
    const IDLER: &str = "AfkBot2";
    const SWING_EVERY: Duration = Duration::from_secs(20);
    const ONLINE_FOR: Duration = Duration::from_secs(75);
    let server = Server::start(Mode::Offline).await;
    server.rcon("setidletimeout 1").await;
    // The container is published on 127.0.0.1 (ADR-0019, S69).
    let connector =
        AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked);
    let (idler, mut idler_events) = connect(&connector, &server, bot(2), offline(IDLER)).await;
    wait_for(&mut idler_events, "the idler's join", |event| {
        *event == SessionEvent::Joined
    })
    .await;
    let (swinger, mut events) = connect(&connector, &server, bot(1), offline(NAME)).await;
    wait_for(&mut events, "the swinger's join", |event| {
        *event == SessionEvent::Joined
    })
    .await;

    let end = Instant::now() + ONLINE_FOR;
    let mut swing = Instant::now();
    while swing < end {
        assert_eq!(
            within("a swing", swinger.perform(GameAction::SwingArm)).await,
            Ok(())
        );
        swing += SWING_EVERY;
        stays_online(&mut events, swing.min(end), "between the swings").await;
    }

    wait_for(&mut idler_events, "the idler's kick for idling", |event| {
        matches!(
            event,
            SessionEvent::Disconnected(DisconnectReason::Kicked(kick))
                if kick.key().map(TranslationKey::as_str) == Some(IDLE_KICK)
        )
    })
    .await;
    let online = server.rcon("list").await;
    assert!(
        online.contains(NAME) && !online.contains(IDLER),
        "the players online: {online:?}"
    );
    within("the teardown", swinger.disconnect()).await;
    within("the idler's teardown", idler.disconnect()).await;
    assert_eq!(connector.pool().live_threads(), 0);
}
