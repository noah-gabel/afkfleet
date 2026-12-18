//! A bot riding a minecart right-clicks as a player sitting there would, its
//! other actions work from the seat, and it's where the server has it during
//! the ride and after it, checked on a real server through RCON (ADR-0026).
//!
//! azalea 0.17.0 has no riding on the client side, so the scenario also reads
//! the bot's own picture: where it thinks it and its minecart are, what it
//! looks at, and the packets it sends and receives. A test-only system and
//! observer, added through the `fault-injection` hook, record them, and a
//! click that does nothing fails with that picture.
//!
//! **A teleport's flags and [azalea-rs/azalea#412].** The release 0.17.0
//! read a teleport's relative flags from other bits than a vanilla server
//! packs them in; azalea's commit `d8efbb83a8` (`fix RelativeMovements`),
//! the one pinned, reads each at vanilla's bit. The checks that hang on how
//! azalea reads them still don't stop the scenario where they fail: the
//! dismount's one teleport, and where a minecart moved by a relative `/tp`
//! leaves the bot and its answers. Each failure is kept, with the flags the
//! server sent, and the scenario fails with all of them at its end, once
//! every other step has run and passed. On the release a dismount's flags
//! were among those misread, and the server put the bot right with a second
//! teleport, so the dismount's check failed there.
//!
//! The scene is a stone platform 20 blocks above the flat world's ground:
//! the world's own animals wander on the ground, and one that walks into the
//! minecart pushes it off its rail (found while writing this). On the
//! platform, the bot looking south:
//!
//! ```text
//!   z = -1.5   a villager
//!   z =  0     a rail with the minecart; a pig two blocks east of it
//!   z =  1     a chest sunk into the floor: seen from the seat, it's
//!              behind the minecart's own box
//!   z =  2     a chest on the floor
//! ```
//!
//! A second scenario, at the file's end, checks the mount that gets a bot on
//! foot into the nearest free minecart, a scripted mode's
//! `vehicle.mount("minecart")` (ADR-0036, D12), on a platform with the rail
//! and the minecart alone. It began as the stopgap step action
//! `enter_minecart` (ADR-0034), removed in the release after 0.2.1.
//!
//! [azalea-rs/azalea#412]: https://github.com/azalea-rs/azalea/issues/412

use core::fmt::Write as _;
use core::ops::RangeInclusive;
use core::time::Duration;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use azalea::BlockPos;
use azalea::app::{App, Update};
use azalea::buf::Ctx;
use azalea::core::hit_result::HitResult;
use azalea::core::position::Vec3;
use azalea::ecs::message::MessageReader;
use azalea::ecs::observer::On;
use azalea::ecs::query::With;
use azalea::ecs::system::Query;
use azalea::entity::dimensions::EntityDimensions;
use azalea::entity::metadata::AbstractMinecart;
use azalea::entity::{LocalEntity, Position};
use azalea::interact::pick::HitResultComponent;
use azalea::packet::game::{ReceiveGamePacketEvent, SendGamePacketEvent};
use azalea::protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket};
use azalea::protocol::write::serialize_packet;
use fleet_core::id::BotId;
use fleet_core::mc::{SessionEvent, SessionHandle};
use fleet_core::mode::{GameAction, HotbarSlot};
use fleet_core::net::TargetPolicy;
use fleet_mc::{AzaleaConnector, McConfig, McSession};

use crate::checks::{data_floats, score, ticks_pass};
use crate::harness::{Mode, Server, WITHIN, bot, connect, offline, wait_for, within};

const NAME: &str = "AfkBot1";
/// The height of the platform's top, where the bot's feet are on foot.
const FLOOR: i32 = -40;
/// The one minecart of the scene.
const CART: &str = "@e[type=minecraft:minecart,tag=cart,limit=1]";
/// How far a seated player's feet are above its minecart's position.
const SEAT: f64 = -0.4125;
/// How long a click's effect may take to show on the server. Shorter than
/// the harness's bound: a click that does nothing is this scenario's
/// subject, and it fails with the bot's picture.
const CLICK: Duration = Duration::from_secs(15);

/// The bot's own picture of the scene, as of its last frame, and the packets
/// it sent and received.
#[derive(Debug, Default)]
struct Picture {
    /// Where the bot thinks its feet are.
    bot: Option<Vec3>,
    /// How far above its feet azalea thinks its eyes are.
    eye_height: Option<f32>,
    /// Where the bot thinks the minecart is.
    cart: Option<Vec3>,
    /// What the bot thinks it looks at.
    hit: Option<HitResult>,
    sent: Vec<ServerboundGamePacket>,
    /// Only the packets that mount, move or dismount the bot, and the
    /// teleports of other entities, the minecart's among them.
    received: Vec<Arc<ClientboundGamePacket>>,
    /// The failed checks that hang on how azalea reads a teleport's flags
    /// (azalea-rs/azalea#412), kept for the scenario's end.
    kept: Vec<String>,
}

/// The relative flags of a teleport, as the server sent them: the int a
/// vanilla server packs with flag n at `1 << n`.
///
/// azalea keeps only what it read of them, so they're written again with
/// azalea's own writer, which packs them as its reader takes them: every
/// flag comes back where the server put it (`riding::beside_azalea`'s
/// `azaleas_writer_gives_back_a_vanilla_servers_flags`). The release 0.17.0
/// dropped vanilla's `ROTATE_DELTA` (`0x100`) here (azalea-rs/azalea#412).
fn flags_sent(packet: &ClientboundGamePacket) -> Option<u32> {
    // The flags are a teleport's last four bytes; an entity's has its
    // `on_ground` after them.
    let after = match packet {
        ClientboundGamePacket::PlayerPosition(_) => 0,
        ClientboundGamePacket::TeleportEntity(_) => 1,
        _ => return None,
    };
    let written = serialize_packet(Ctx::default(), packet).ok()?;
    let end = written.len().checked_sub(after)?;
    let flags = written.get(end.checked_sub(4)?..end)?;
    Some(u32::from_be_bytes(flags.try_into().ok()?))
}

/// A teleport, for a report: what and where to, the flags as the server
/// sent them, and azalea's reading of them. `None` for another packet.
fn teleport_line(packet: &ClientboundGamePacket) -> Option<String> {
    let (what, change, relative) = match packet {
        ClientboundGamePacket::PlayerPosition(teleport) => (
            format!("the bot's teleport {}", teleport.id),
            &teleport.change,
            &teleport.relative,
        ),
        ClientboundGamePacket::TeleportEntity(teleport) => (
            format!("the teleport of entity {:?}", teleport.id),
            &teleport.change,
            &teleport.relative,
        ),
        _ => return None,
    };
    let flags =
        flags_sent(packet).map_or_else(|| "unknown".to_owned(), |flags| format!("{flags:#06x}"));
    Some(format!(
        "{what}: position {:?}, velocity {:?}, look ({}, {}); flags as sent {flags}; \
         azalea's reading {relative:?}",
        change.pos,
        change.delta,
        change.look_direction.y_rot(),
        change.look_direction.x_rot(),
    ))
}

/// A received packet, for a report: a teleport with its flags (see
/// [`teleport_line`]), any other in full.
fn received_line(packet: &ClientboundGamePacket) -> String {
    teleport_line(packet).unwrap_or_else(|| format!("{packet:?}"))
}

/// A place in a [`Picture`]'s packet lists.
#[derive(Debug, Clone, Copy)]
struct Mark {
    sent: usize,
    received: usize,
}

/// An App hook that records `tested`'s picture in `picture`.
fn watch(
    tested: BotId,
    picture: &Arc<Mutex<Picture>>,
) -> impl Fn(BotId, &mut App) + Send + Sync + 'static {
    let picture = Arc::clone(picture);
    move |bot_id, app| {
        if bot_id != tested {
            return;
        }
        let seen = Arc::clone(&picture);
        app.add_systems(
            Update,
            move |bots: Query<
                (&Position, &EntityDimensions, Option<&HitResultComponent>),
                With<LocalEntity>,
            >,
                  carts: Query<&Position, With<AbstractMinecart>>,
                  mut packets: MessageReader<ReceiveGamePacketEvent>| {
                let mut picture = seen.lock().unwrap();
                if let Some((position, dimensions, hit)) = bots.iter().next() {
                    picture.bot = Some(**position);
                    picture.eye_height = Some(dimensions.eye_height);
                    picture.hit = hit.map(|hit| (**hit).clone());
                }
                picture.cart = carts.iter().next().map(|position| **position);
                for received in packets.read() {
                    if matches!(
                        &*received.packet,
                        ClientboundGamePacket::SetPassengers(_)
                            | ClientboundGamePacket::PlayerPosition(_)
                            | ClientboundGamePacket::TeleportEntity(_)
                            | ClientboundGamePacket::RemoveEntities(_)
                    ) {
                        picture.received.push(Arc::clone(&received.packet));
                    }
                }
            },
        );
        let seen = Arc::clone(&picture);
        app.add_observer(move |sent: On<SendGamePacketEvent>| {
            seen.lock().unwrap().sent.push(sent.event().packet.clone());
        });
    }
}

/// Prints the bot's picture and its last packets when the scenario fails,
/// whichever step and check it fails in.
struct Evidence(Arc<Mutex<Picture>>);

impl Drop for Evidence {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        let picture = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        eprintln!("the bot's own position: {:?}", picture.bot);
        eprintln!("azalea's eye height:    {:?}", picture.eye_height);
        eprintln!("the bot's cart:         {:?}", picture.cart);
        eprintln!("the bot's target:       {:?}", picture.hit);
        eprintln!("the last packets that mounted, moved or dismounted it:");
        let skipped = picture.received.len().saturating_sub(8);
        for packet in picture.received.iter().skip(skipped) {
            eprintln!("  {}", received_line(packet));
        }
        eprintln!("the checks kept for the end (azalea-rs/azalea#412):");
        for kept in &picture.kept {
            eprintln!("  {kept}");
        }
        eprintln!("the last packets it sent:");
        let sent: Vec<_> = picture
            .sent
            .iter()
            .filter(|packet| {
                !matches!(
                    packet,
                    ServerboundGamePacket::KeepAlive(_)
                        | ServerboundGamePacket::ClientTickEnd(_)
                        | ServerboundGamePacket::ChunkBatchReceived(_)
                )
            })
            .collect();
        for packet in sent.iter().skip(sent.len().saturating_sub(24)) {
            eprintln!("  {packet:?}");
        }
    }
}

/// Whether two positions are within a hundredth of a block: the server's
/// come through RCON as rounded text.
fn close(a: Vec3, b: Vec3) -> bool {
    a.distance_squared_to(b) < 0.01 * 0.01
}

/// The bot under test, its server and its picture.
struct Scene {
    server: Server,
    session: McSession,
    picture: Arc<Mutex<Picture>>,
}

impl Scene {
    async fn perform(&self, action: GameAction) {
        assert_eq!(
            within("an action", self.session.perform(action)).await,
            Ok(()),
            "{action:?}"
        );
    }

    /// Looks at `yaw` and `pitch` and lets the bot's target catch up.
    async fn look(&self, yaw: f32, pitch: f32) {
        self.perform(GameAction::Look { yaw, pitch }).await;
        self.server.sees_rotation(NAME, yaw, pitch).await;
        ticks_pass(&self.session, 3).await;
    }

    async fn select(&self, slot: u8) {
        let slot = HotbarSlot::try_from(slot).unwrap();
        self.perform(GameAction::SelectHotbarSlot { slot }).await;
        self.server
            .eventually(
                "the slot selected",
                &format!("data get entity {NAME} SelectedItemSlot"),
                |output| data_floats(output) == [f32::from(slot.get())],
            )
            .await;
    }

    fn mark(&self) -> Mark {
        let picture = self.picture.lock().unwrap();
        Mark {
            sent: picture.sent.len(),
            received: picture.received.len(),
        }
    }

    /// The packets the bot sent since `since`.
    fn sent_since(&self, since: Mark) -> Vec<ServerboundGamePacket> {
        let picture = self.picture.lock().unwrap();
        picture.sent.iter().skip(since.sent).cloned().collect()
    }

    /// How many teleports the server sent the bot since `since`.
    fn teleports_since(&self, since: Mark) -> usize {
        let picture = self.picture.lock().unwrap();
        picture
            .received
            .iter()
            .skip(since.received)
            .filter(|packet| matches!(&***packet, ClientboundGamePacket::PlayerPosition(_)))
            .count()
    }

    /// The IDs of the server's teleports of the bot since `since`, in order.
    fn teleport_ids_since(&self, since: Mark) -> Vec<u32> {
        let picture = self.picture.lock().unwrap();
        picture
            .received
            .iter()
            .skip(since.received)
            .filter_map(|packet| match &**packet {
                ClientboundGamePacket::PlayerPosition(teleport) => Some(teleport.id),
                _ => None,
            })
            .collect()
    }

    /// Where each of the server's teleports of the bot since `since` put
    /// it, in order: the packet's own position, which is absolute unless its
    /// flags say otherwise.
    fn teleported_to_since(&self, since: Mark) -> Vec<Vec3> {
        let picture = self.picture.lock().unwrap();
        picture
            .received
            .iter()
            .skip(since.received)
            .filter_map(|packet| match &**packet {
                ClientboundGamePacket::PlayerPosition(teleport) => Some(teleport.change.pos),
                _ => None,
            })
            .collect()
    }

    /// The teleports since `since`, the bot's and other entities', each
    /// with its flags as the server sent them.
    fn teleport_lines_since(&self, since: Mark) -> Vec<String> {
        let picture = self.picture.lock().unwrap();
        picture
            .received
            .iter()
            .skip(since.received)
            .filter_map(|packet| teleport_line(packet))
            .collect()
    }

    /// The bot's answers to teleports since `since`, in order: each
    /// teleport's ID and the position the answer says.
    fn answers_since(&self, since: Mark) -> Vec<(u32, Vec3)> {
        self.sent_since(since)
            .iter()
            .filter_map(|packet| match packet {
                ServerboundGamePacket::AcceptTeleportation(answer) => {
                    Some((answer.id, answer.position))
                }
                _ => None,
            })
            .collect()
    }

    /// Since `since`, the server teleported the bot, and the bot answered
    /// each teleport once, in order, with 26.4's `AcceptTeleportation`.
    /// Returns the answers.
    async fn answered_each_teleport_once(&self, what: &str, since: Mark) -> Vec<(u32, Vec3)> {
        let teleports = self.teleport_ids_since(since);
        let answers = self.answers_since(since);
        let answered: Vec<u32> = answers.iter().map(|(id, _)| *id).collect();
        assert!(
            !teleports.is_empty() && answered == teleports,
            "{what}: the teleports {teleports:?}, the answers {answers:?}\n{}",
            self.report(since).await
        );
        answers
    }

    /// Keeps a failed check that hangs on how azalea reads a teleport's
    /// flags (azalea-rs/azalea#412) for the scenario's end, so the steps
    /// after it still run.
    fn keep(&self, failed: String) {
        eprintln!("kept for the end: {failed}");
        self.picture.lock().unwrap().kept.push(failed);
    }

    /// Fails with every check kept for the end.
    fn has_kept_nothing(&self) {
        let kept = self.picture.lock().unwrap().kept.clone();
        assert!(
            kept.is_empty(),
            "{} checks that hang on a teleport's flags (azalea-rs/azalea#412) failed:\n{}",
            kept.len(),
            kept.join("\n")
        );
    }

    /// Where the bot thinks its feet are.
    fn own_position(&self) -> Vec3 {
        self.picture
            .lock()
            .unwrap()
            .bot
            .expect("the bot has no position yet")
    }

    /// Where the server has the one entity `selector` names.
    async fn server_position(&self, selector: &str) -> Vec3 {
        let output = self
            .server
            .rcon(&format!("data get entity {selector} Pos"))
            .await;
        match data_floats(&output).as_slice() {
            [x, y, z] => Vec3::new(f64::from(*x), f64::from(*y), f64::from(*z)),
            _ => panic!("no position of {selector}: {output}"),
        }
    }

    /// Teleports the bot onto the platform at `x` and `z`, looking south,
    /// and waits until the teleport has reached it: it may stand there
    /// already, and a teleport that arrives later would undo a look.
    async fn is_moved_to(&self, what: &str, x: f64, z: f64) {
        let before = self.mark();
        self.server
            .rcon(&format!("tp {NAME} {x} {FLOOR} {z} 0 0"))
            .await;
        let wanted = Vec3::new(x, f64::from(FLOOR), z);
        within(what, async {
            while self.teleports_since(before) == 0 || !close(self.own_position(), wanted) {
                tokio::task::yield_now().await;
            }
        })
        .await;
    }

    /// Waits until the bot's own position is the server's, reading both
    /// again each round: after a dismount, both still settle for a moment.
    async fn is_where_the_server_has_it(&self, what: &str) {
        let deadline = Instant::now() + WITHIN;
        loop {
            let server = self.server_position(NAME).await;
            let own = self.own_position();
            if close(own, server) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{what}: the bot's own {own:?}, the server's {server:?}"
            );
        }
    }

    /// Waits until the server has the bot riding, or not.
    async fn server_has_it_riding(&self, what: &str, riding: bool) {
        self.server
            .eventually(
                what,
                &format!("data get entity {NAME} RootVehicle"),
                // On foot there's no such data, and the answer says so.
                |output| output.contains("has the following entity data") == riding,
            )
            .await;
    }

    /// The bot rides, and both the server and the bot itself have it at a
    /// seated player's place in the minecart.
    async fn is_seated(&self, what: &str) {
        self.server_has_it_riding(what, true).await;
        if let Err(apart) = self.seated_within(WITHIN).await {
            panic!("{what}: {apart}");
        }
    }

    /// Waits until both the server and the bot itself have it at a seated
    /// player's place in the minecart; if they don't within `bound`, says
    /// where each had it.
    async fn seated_within(&self, bound: Duration) -> Result<(), String> {
        // Read again each round: a minecart that was just moved settles
        // over a tick or two, and its passenger with it.
        let deadline = Instant::now() + bound;
        loop {
            let seat = self.server_position(CART).await.up(SEAT);
            let server = self.server_position(NAME).await;
            let own = self.own_position();
            if close(server, seat) && close(own, seat) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "the seat {seat:?}, the server's {server:?}, the bot's own {own:?}"
                ));
            }
        }
    }

    /// How many packets with its position the bot sent since `since`. A
    /// passenger sends none: a server ignores them.
    fn positions_sent_since(&self, since: Mark) -> usize {
        self.sent_since(since)
            .iter()
            .filter(|packet| {
                matches!(
                    packet,
                    ServerboundGamePacket::MovePlayerPos(_)
                        | ServerboundGamePacket::MovePlayerPosRot(_)
                )
            })
            .count()
    }

    /// The bot's score for `objective`; an unset score is 0.
    async fn score(&self, objective: &str) -> i64 {
        let output = self
            .server
            .rcon(&format!("scoreboard players get {NAME} {objective}"))
            .await;
        score(&output).unwrap_or(0)
    }

    /// Waits until the bot's score for `objective` is `wanted`. Fails with
    /// the bot's picture and its packets since `since` after [`CLICK`].
    async fn scores(&self, what: &str, objective: &str, wanted: i64, since: Mark) {
        self.scores_within(what, objective, wanted..=wanted, since)
            .await;
    }

    /// As [`Self::scores`], for a score within `wanted`.
    async fn scores_within(
        &self,
        what: &str,
        objective: &str,
        wanted: RangeInclusive<i64>,
        since: Mark,
    ) {
        let deadline = Instant::now() + CLICK;
        loop {
            let scored = self.score(objective).await;
            if wanted.contains(&scored) {
                return;
            }
            if Instant::now() >= deadline {
                let report = self.report(since).await;
                panic!("{what}: the bot's `{objective}` is {scored}, not {wanted:?}\n{report}");
            }
        }
    }

    /// The server's and the bot's picture, and the bot's packets since
    /// `since`: movement packets counted by kind, the others in full.
    async fn report(&self, since: Mark) -> String {
        let server_bot = self
            .server
            .rcon(&format!("data get entity {NAME} Pos"))
            .await;
        let server_cart = self
            .server
            .rcon(&format!("data get entity {CART} Pos"))
            .await;
        let picture = self.picture.lock().unwrap();
        let mut report = String::new();
        let _ = writeln!(report, "the server's bot:  {server_bot}");
        let _ = writeln!(report, "the server's cart: {server_cart}");
        let _ = writeln!(report, "the bot's own position: {:?}", picture.bot);
        let _ = writeln!(report, "azalea's eye height:    {:?}", picture.eye_height);
        let _ = writeln!(report, "the bot's cart:         {:?}", picture.cart);
        let _ = writeln!(report, "the bot's target:       {:?}", picture.hit);
        let _ = writeln!(report, "received since:");
        for packet in picture.received.iter().skip(since.received) {
            let _ = writeln!(report, "  {}", received_line(packet));
        }
        let _ = writeln!(report, "sent since:");
        let mut moves = [0_usize; 4];
        let mut last_move = None;
        for packet in picture.sent.iter().skip(since.sent) {
            let kind = match packet {
                ServerboundGamePacket::MovePlayerPos(_) => 0,
                ServerboundGamePacket::MovePlayerPosRot(_) => 1,
                ServerboundGamePacket::MovePlayerRot(_) => 2,
                ServerboundGamePacket::MovePlayerStatusOnly(_) => 3,
                ServerboundGamePacket::KeepAlive(_)
                | ServerboundGamePacket::ClientTickEnd(_)
                | ServerboundGamePacket::ChunkBatchReceived(_) => continue,
                other => {
                    let _ = writeln!(report, "  {other:?}");
                    continue;
                }
            };
            moves[kind] += 1;
            last_move = Some(packet);
        }
        let _ = writeln!(
            report,
            "  movement packets: {} Pos, {} PosRot, {} Rot, {} StatusOnly; the last: {last_move:?}",
            moves[0], moves[1], moves[2], moves[3]
        );
        report
    }

    /// The click since `since` was on the block at `wanted`, and on no
    /// entity.
    fn clicked_the_block(&self, what: &str, wanted: BlockPos, since: Mark) {
        let sent = self.sent_since(since);
        assert!(
            sent.iter().any(|packet| matches!(
                packet,
                ServerboundGamePacket::UseItemOn(click) if click.block_hit.block_pos == wanted
            )),
            "{what}: no click on {wanted:?} in {sent:?}"
        );
        assert!(
            !sent
                .iter()
                .any(|packet| matches!(packet, ServerboundGamePacket::Interact(_))),
            "{what}: a click on an entity in {sent:?}"
        );
    }
}

/// On foot, the bot opens the chest two blocks south of it: the scenario's
/// way of checking a click, before any riding and after it.
async fn opens_the_chest_on_foot(scene: &Scene, opened: i64) {
    scene
        .is_moved_to("the bot's arrival at the chest", 0.5, 0.5)
        .await;
    // From eyes 1.62 above the floor to the chest's middle, 2 blocks south.
    scene.look(0.0, 29.0).await;
    let before = scene.mark();

    scene.perform(GameAction::UseItem).await;

    scene
        .scores("a click on foot", "chests", opened, before)
        .await;
    scene.clicked_the_block("a click on foot", BlockPos::new(0, FLOOR, 2), before);
}

/// Puts the bot into the minecart. The server teleports it to its seat,
/// keeping its look (flags azalea reads right), and the bot answers from
/// there.
async fn mounts(scene: &Scene) {
    let before = scene.mark();
    let output = scene
        .server
        .rcon(&format!("ride {NAME} mount {CART}"))
        .await;
    assert!(output.contains("started riding"), "{output}");
    scene.is_seated("the bot's mount").await;

    let seat = scene.server_position(CART).await.up(SEAT);
    let answers = scene
        .answered_each_teleport_once("the bot's mount", before)
        .await;
    assert!(
        answers.iter().all(|(_, at)| close(*at, seat)),
        "the bot's mount: the seat {seat:?}, the answers {answers:?}\n{}",
        scene.report(before).await
    );
}

/// Sitting in the minecart, the bot opens the chest on the floor, as a
/// player does: its line of sight passes above the minecart's box.
async fn opens_the_chest_from_the_minecart(scene: &Scene) {
    // From a seated player's eyes, 1.27 above the floor, to the chest's
    // middle.
    scene.look(0.0, 21.0).await;
    let before = scene.mark();

    scene.perform(GameAction::UseItem).await;

    scene
        .scores("a click from the minecart", "chests", 2, before)
        .await;
    scene.clicked_the_block(
        "a click from the minecart",
        BlockPos::new(0, FLOOR, 2),
        before,
    );
}

/// The bot opens the chest sunk into the floor in front of the minecart:
/// its line of sight passes through the minecart's own box, which a player
/// clicks through.
async fn opens_the_chest_behind_its_own_minecart(scene: &Scene) {
    // Steeply down: through the minecart's top and front onto the chest's lid.
    scene.look(0.0, 54.0).await;
    let before = scene.mark();

    scene.perform(GameAction::UseItem).await;

    scene
        .scores("a click through the own minecart", "chests", 3, before)
        .await;
    scene.clicked_the_block(
        "a click through the own minecart",
        BlockPos::new(0, FLOOR - 1, 1),
        before,
    );
}

/// The bot right-clicks the villager north of it: an entity it faces.
///
/// azalea sends an entity click as two identical packets, on foot too
/// ("most of the time vanilla really does send two identical interact
/// packets like this"), and the server counts a talk for each.
async fn talks_to_the_villager(scene: &Scene) {
    scene.look(180.0, 9.0).await;
    let before = scene.mark();

    scene.perform(GameAction::UseItem).await;

    scene
        .scores_within("a click on the villager", "talks", 1..=2, before)
        .await;
}

/// `HoldUse` draws a bow from the seat: nothing is shot while the bot
/// holds, one arrow when it lets go.
async fn draws_and_shoots_a_bow(scene: &Scene) {
    for command in [
        format!("item replace entity {NAME} hotbar.1 with minecraft:bow"),
        format!("item replace entity {NAME} inventory.0 with minecraft:arrow 16"),
    ] {
        scene.server.rcon(&command).await;
    }
    scene.select(1).await;
    scene.look(0.0, -60.0).await;
    let before = scene.mark();

    scene.perform(GameAction::HoldUse { on: true }).await;
    // A bow at full draw takes 20 ticks.
    ticks_pass(&scene.session, 25).await;
    let while_held = scene.score("bows").await;
    scene.perform(GameAction::HoldUse { on: false }).await;

    assert_eq!(while_held, 0, "an arrow was shot while held");
    scene
        .scores("the arrow shot on the release", "bows", 1, before)
        .await;
    // The bot's own picture shows a projectile right in front of it for a
    // while (found in P3.9), where the next click would land.
    scene.server.rcon("kill @e[type=minecraft:arrow]").await;
    ticks_pass(&scene.session, 3).await;
}

/// The bot's other actions from the seat: a turn, a swing (26.4's `Punch`
/// on the wire), a thrown snowball from another slot, an attack and a jump.
/// None of them moves it out of its seat, and it sends no position while it
/// sits: a server ignores a passenger's.
async fn acts_from_the_seat(scene: &Scene) {
    let seated = scene.mark();

    scene.look(0.0, -60.0).await;
    scene
        .perform(GameAction::Turn {
            yaw: 90.0,
            pitch: 10.0,
        })
        .await;
    scene.server.sees_rotation(NAME, 90.0, -50.0).await;

    let before = scene.mark();
    scene.perform(GameAction::SwingArm).await;
    within("the swing sent", async {
        while !scene
            .sent_since(before)
            .iter()
            .any(|packet| matches!(packet, ServerboundGamePacket::Punch(_)))
        {
            tokio::task::yield_now().await;
        }
    })
    .await;

    scene
        .server
        .rcon(&format!(
            "item replace entity {NAME} hotbar.2 with minecraft:snowball 16"
        ))
        .await;
    scene.select(2).await;
    scene.look(0.0, -60.0).await;
    let before = scene.mark();
    scene.perform(GameAction::UseItem).await;
    scene
        .scores("a snowball thrown from the seat", "snowballs", 1, before)
        .await;
    scene.server.rcon("kill @e[type=minecraft:snowball]").await;

    // The pig two blocks east, with an empty hand.
    scene.select(0).await;
    scene.look(-90.0, 27.0).await;
    scene.perform(GameAction::AttackFacingEntity).await;
    scene
        .server
        .eventually(
            "the pig hurt from the seat",
            "data get entity @e[type=minecraft:pig,tag=neighbour,limit=1] Health",
            |output| matches!(data_floats(output).as_slice(), [health] if *health < 10.0),
        )
        .await;

    scene.perform(GameAction::Jump).await;
    ticks_pass(&scene.session, 10).await;

    scene.is_seated("the bot after its actions").await;
    assert_eq!(scene.positions_sent_since(seated), 0);
}

/// The flags of the teleport a minecart's move gives its passenger, and
/// how a failure of the move's checks is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flags {
    /// An absolute `/tp` keeps the look alone (`0x18`), as a mount does,
    /// which the release 0.17.0 read right too. Where the move leaves the
    /// bot is checked at once.
    Absolute,
    /// A relative `/tp` adds the axes it's relative on and their
    /// velocities, which the release 0.17.0 misread (azalea-rs/azalea#412)
    /// and the pinned commit reads right. Where the move leaves the bot is
    /// checked too, and a failure kept for the scenario's end.
    Relative,
}

/// How long a moved minecart's passenger may take to settle at its seat
/// after a relative `/tp`, whose flags the release 0.17.0 misread
/// (azalea-rs/azalea#412): a failure there is kept for the scenario's end,
/// and the scenario goes on.
const SETTLE: Duration = Duration::from_secs(15);

/// The server moves the minecart with `command`, and the bot in it. The
/// server teleports a moved minecart's passenger with it, with the flags of
/// the `/tp`. The bot answers each teleport once, with 26.4's
/// `AcceptTeleportation`, and sends no position. The bot's own position is
/// at the seat the server has it at, and each answer is where the teleport
/// put it: an absolute one says so itself (the minecart may still settle
/// after it, 0.0625 up onto a rail), a relative one puts it at the seat. How
/// far that hangs on azalea's reading of the flags is `flags`.
async fn moves_the_minecart(scene: &Scene, what: &str, command: &str, flags: Flags) {
    let before = scene.mark();

    let output = scene.server.rcon(command).await;
    assert!(output.contains("Teleported"), "{what}: {output}");
    scene.server_has_it_riding(what, true).await;
    let settled = scene.seated_within(SETTLE).await;
    // Whatever the bot's picture is after the move, its answers have come.
    ticks_pass(&scene.session, 5).await;

    let seat = scene.server_position(CART).await.up(SEAT);
    let answers = scene.answered_each_teleport_once(what, before).await;
    assert_eq!(
        scene.positions_sent_since(before),
        0,
        "{what}: positions sent\n{}",
        scene.report(before).await
    );
    for line in scene.teleport_lines_since(before) {
        // For the record: the flags of a passenger's teleport after a
        // `/tp` of its minecart were first measured here.
        eprintln!("{what}: {line}");
    }
    let mut failed = Vec::new();
    if let Err(apart) = settled {
        failed.push(apart);
    }
    let expected = match flags {
        Flags::Absolute => scene.teleported_to_since(before),
        Flags::Relative => vec![seat; answers.len()],
    };
    if !answers
        .iter()
        .zip(&expected)
        .all(|((_, at), expected)| close(*at, *expected))
    {
        failed.push(format!(
            "the answers {answers:?}, not at {expected:?}; the seat {seat:?}"
        ));
    }
    if failed.is_empty() {
        return;
    }
    let failed = format!(
        "{what}: {}\n  {}",
        failed.join("; "),
        scene.teleport_lines_since(before).join("\n  ")
    );
    match flags {
        Flags::Absolute => panic!("{failed}\n{}", scene.report(before).await),
        Flags::Relative => scene.keep(failed),
    }
}

/// The minecart moves with the bot in it, by an absolute `/tp` and by
/// relative ones, and back onto its rail: the bot follows its seat, and
/// answers each teleport from it (see [`moves_the_minecart`]).
async fn follows_its_minecart(scene: &Scene) {
    moves_the_minecart(
        scene,
        "the minecart moved by an absolute /tp",
        &format!("tp {CART} -3.5 {FLOOR} 0.5"),
        Flags::Absolute,
    )
    .await;
    // A vanilla server packs each axis's flag and its velocity's: `0xff`
    // with the look's, which the release 0.17.0 read right by chance.
    moves_the_minecart(
        scene,
        "the minecart moved by a /tp relative on every axis",
        &format!("execute as {CART} at @s run tp @s ~-1 ~ ~"),
        Flags::Relative,
    )
    .await;
    // `0x39`, which the release 0.17.0 read as relative on z alone.
    moves_the_minecart(
        scene,
        "the minecart moved by a /tp relative on x alone",
        &format!("execute as {CART} at @s run tp @s ~1 {FLOOR} 0.5"),
        Flags::Relative,
    )
    .await;
    moves_the_minecart(
        scene,
        "the minecart back on its rail",
        &format!("tp {CART} 0.5 {FLOOR} 0.5"),
        Flags::Absolute,
    )
    .await;
}

/// After a ride that ended since `since`, the bot is where the server has
/// it, on foot, and stays there: the server sent the dismount's one
/// teleport and never pulls it back.
///
/// The release 0.17.0 took the dismount's absolute position for a relative
/// one (azalea-rs/azalea#412), and the server put the bot right with a
/// second teleport; the pinned commit reads it as sent. The count of
/// teleports is still kept for the scenario's end, as strict as ever, and
/// the steps after this one still run.
async fn has_left(scene: &Scene, what: &str, since: Mark) {
    scene.server_has_it_riding(what, false).await;
    scene.is_where_the_server_has_it(what).await;

    ticks_pass(&scene.session, 40).await;

    let server = scene.server_position(NAME).await;
    let own = scene.own_position();
    assert!(
        close(own, server),
        "{what}: the bot's {own:?}, the server's {server:?}"
    );
    let teleports = scene.teleports_since(since);
    if teleports != 1 {
        scene.keep(format!(
            "{what}: {teleports} teleports, not 1\n  {}",
            scene.teleport_lines_since(since).join("\n  ")
        ));
    }
}

/// The bot leaves the minecart as a player does, by sneaking.
async fn dismounts_by_sneaking(scene: &Scene) {
    let before = scene.mark();

    scene.perform(GameAction::Sneak { on: true }).await;

    has_left(scene, "the dismount", before).await;
    // A sneaking player gets out of any vehicle at once.
    scene.perform(GameAction::Sneak { on: false }).await;
    ticks_pass(&scene.session, 5).await;
}

/// The minecart breaks under the bot.
async fn loses_its_minecart(scene: &Scene) {
    let before = scene.mark();

    scene.server.rcon(&format!("kill {CART}")).await;

    has_left(scene, "the minecart's end", before).await;
}

#[tokio::test]
async fn slow_riding_scenario() {
    let server = Server::start(Mode::Offline).await;
    let picture = Arc::new(Mutex::new(Picture::default()));
    let _evidence = Evidence(Arc::clone(&picture));
    // The container is published on 127.0.0.1, which only the offline
    // scenario checks (ADR-0019, S69).
    let connector = AzaleaConnector::new(&McConfig::default())
        .with_targets(TargetPolicy::Unchecked)
        .with_app_hook(watch(bot(1), &picture));
    let (session, mut events) = connect(&connector, &server, bot(1), offline(NAME)).await;
    wait_for(&mut events, "the bot's join", |event| {
        *event == SessionEvent::Joined
    })
    .await;
    let below = FLOOR - 1;
    for command in [
        format!("fill -6 {below} -5 6 {below} 6 minecraft:stone"),
        format!("setblock 0 {FLOOR} 2 minecraft:chest"),
        format!("setblock 0 {below} 1 minecraft:chest"),
        "scoreboard objectives add chests minecraft.custom:minecraft.open_chest".to_owned(),
        "scoreboard objectives add talks minecraft.custom:minecraft.talked_to_villager".to_owned(),
        "scoreboard objectives add bows minecraft.used:minecraft.bow".to_owned(),
        "scoreboard objectives add snowballs minecraft.used:minecraft.snowball".to_owned(),
    ] {
        server.rcon(&command).await;
    }
    let scene = Scene {
        server,
        session,
        picture,
    };

    opens_the_chest_on_foot(&scene, 1).await;

    // The bot steps aside for the rail, the minecart and its neighbours.
    scene.is_moved_to("the bot's step aside", 3.5, 3.5).await;
    for command in [
        format!("setblock 0 {FLOOR} 0 minecraft:rail"),
        format!("summon minecraft:minecart 0.5 {FLOOR} 0.5 {{Tags:[\"cart\"]}}"),
        format!("summon minecraft:villager 0.5 {FLOOR} -1.5 {{NoAI:1b,Silent:1b}}"),
        format!("summon minecraft:pig 2.0 {FLOOR} 0.5 {{NoAI:1b,Silent:1b,Tags:[\"neighbour\"]}}"),
    ] {
        scene.server.rcon(&command).await;
    }

    mounts(&scene).await;
    opens_the_chest_from_the_minecart(&scene).await;
    opens_the_chest_behind_its_own_minecart(&scene).await;
    talks_to_the_villager(&scene).await;
    draws_and_shoots_a_bow(&scene).await;
    acts_from_the_seat(&scene).await;
    follows_its_minecart(&scene).await;
    dismounts_by_sneaking(&scene).await;
    mounts(&scene).await;
    loses_its_minecart(&scene).await;
    // The broken minecart's item would be picked up into the bot's hand.
    scene.server.rcon("kill @e[type=minecraft:item]").await;
    opens_the_chest_on_foot(&scene, 4).await;

    within("the teardown", scene.session.disconnect()).await;
    assert_eq!(connector.pool().live_threads(), 0);
    scene.has_kept_nothing();
}

// --- Getting into the nearest minecart (ADR-0034) ---

/// How long the action looks for a minecart, in game ticks: fleet-mc's
/// `riding::enter::PATIENCE`, and a second more.
const PATIENCE_AND_MORE: usize = 220;

/// Where the bot's own look packets since `since` pointed, in order.
fn looks_sent_since(scene: &Scene, since: Mark) -> Vec<(f32, f32)> {
    scene
        .sent_since(since)
        .iter()
        .filter_map(|packet| match packet {
            ServerboundGamePacket::MovePlayerRot(look) => Some(look.look_direction),
            ServerboundGamePacket::MovePlayerPosRot(look) => Some(look.look_direction),
            _ => None,
        })
        .map(|look| (look.y_rot(), look.x_rot()))
        .collect()
}

/// How many clicks on an entity the bot sent since `since`.
fn entity_clicks_since(scene: &Scene, since: Mark) -> usize {
    scene
        .sent_since(since)
        .iter()
        .filter(|packet| matches!(packet, ServerboundGamePacket::Interact(_)))
        .count()
}

/// The one click on an entity since `since` came right after a look at the
/// minecart, `yaw` and `pitch` away, and the last look the bot sent since
/// is its own, `own`: it turned to the minecart, clicked and turned back.
async fn turned_clicked_and_turned_back(
    scene: &Scene,
    since: Mark,
    (yaw, pitch): (f32, RangeInclusive<f32>),
    own: (f32, f32),
) {
    let sent = scene.sent_since(since);
    let clicked = sent
        .iter()
        .position(|packet| matches!(packet, ServerboundGamePacket::Interact(_)));
    let turned = clicked
        .and_then(|clicked| sent.get(clicked.checked_sub(1)?))
        .and_then(|packet| match packet {
            ServerboundGamePacket::MovePlayerRot(look) => Some(look.look_direction),
            _ => None,
        });
    assert!(
        turned
            .is_some_and(|look| (look.y_rot() - yaw).abs() < 1.0 && pitch.contains(&look.x_rot())),
        "no look at the minecart right before the click: {}",
        scene.report(since).await
    );
    assert_eq!(
        entity_clicks_since(scene, since),
        1,
        "{}",
        scene.report(since).await
    );
    let looks = looks_sent_since(scene, since);
    assert!(
        looks
            .last()
            .is_some_and(|(yaw, pitch)| (yaw - own.0).abs() < 0.5 && (pitch - own.1).abs() < 0.5),
        "{looks:?}"
    );
}

/// Far from the minecart, the action does nothing: no click, no turn, for
/// as long as it looks for one. After that, a minecart within reach is
/// left alone.
async fn finds_no_minecart_out_of_reach(scene: &Scene) {
    scene
        .is_moved_to("the bot's place far from the minecart", 4.5, 5.5)
        .await;
    scene.look(90.0, 10.0).await;
    let before = scene.mark();

    scene.perform(GameAction::Mount).await;
    ticks_pass(&scene.session, PATIENCE_AND_MORE).await;
    let waited = scene.mark();
    scene
        .is_moved_to("the bot's place beside the minecart", 1.5, 0.5)
        .await;
    ticks_pass(&scene.session, 20).await;

    assert_eq!(entity_clicks_since(scene, before), 0);
    // Until the move: azalea 0.17.0's answer to a teleport leaves what it
    // last sent as it was, so its next position packet after the move says
    // the teleport's look.
    let sent = scene.sent_since(before);
    assert!(
        !sent
            .iter()
            .take(waited.sent - before.sent)
            .any(|packet| matches!(
                packet,
                ServerboundGamePacket::MovePlayerRot(_)
                    | ServerboundGamePacket::MovePlayerPosRot(_)
            )),
        "{}",
        scene.report(before).await
    );
    scene
        .server_has_it_riding("the bot whose patience ran out", false)
        .await;
}

/// On foot one block east of the minecart, the bot gets in: it turns to
/// the minecart, clicks it once and turns back. The look step right after
/// the action, as a mode runs its steps back to back, is the bot's look
/// in the seat.
async fn gets_in_from_beside_it_and_the_next_look_applies(scene: &Scene) {
    scene
        .is_moved_to("the bot's place beside the minecart", 1.5, 0.5)
        .await;
    let before = scene.mark();

    scene.perform(GameAction::Mount).await;
    scene
        .perform(GameAction::Look {
            yaw: -45.0,
            pitch: 20.0,
        })
        .await;

    scene.is_seated("the bot that got in").await;
    scene.server.sees_rotation(NAME, -45.0, 20.0).await;
    ticks_pass(&scene.session, 20).await;
    scene.server.sees_rotation(NAME, -45.0, 20.0).await;
    scene.is_seated("the bot a second later").await;
    // The minecart's middle is a block west of the bot's eyes and 1.2
    // below them.
    turned_clicked_and_turned_back(scene, before, (90.0, 49.0..=52.0), (-45.0, 20.0)).await;
    assert_eq!(scene.teleports_since(before), 1, "the mount's teleport");
}

/// A seated bot stays seated and does nothing.
async fn stays_seated(scene: &Scene) {
    let before = scene.mark();

    scene.perform(GameAction::Mount).await;
    ticks_pass(&scene.session, 10).await;

    assert_eq!(entity_clicks_since(scene, before), 0);
    assert_eq!(looks_sent_since(scene, before), []);
    assert_eq!(scene.teleports_since(before), 0);
    scene.is_seated("the seated bot").await;
    scene.server.sees_rotation(NAME, -45.0, 20.0).await;
}

/// The server takes the bot out of its minecart and the bot leaves, as
/// after a restart that puts a bot back beside its minecart. It joins
/// again and runs the action at once, as a mode's steps at start do,
/// when it has no minecart within its reach yet: it's in again, looking
/// where the server had it look.
async fn gets_in_right_after_a_join(scene: Scene, connector: &AzaleaConnector) -> Scene {
    let output = scene.server.rcon(&format!("ride {NAME} dismount")).await;
    assert!(output.contains("stopped riding"), "{output}");
    // The release 0.17.0 misread the dismount's teleport
    // (azalea-rs/azalea#412) and the server put the bot right with a second
    // one: the wait below ends after any such, and the dismount's count is
    // the riding scenario's.
    scene.server_has_it_riding("the bot taken out", false).await;
    scene.is_where_the_server_has_it("the bot taken out").await;
    let Scene {
        server,
        session,
        picture,
    } = scene;
    within("the bot's leaving", session.disconnect()).await;

    let (session, mut events) = connect(connector, &server, bot(1), offline(NAME)).await;
    wait_for(&mut events, "the bot's second join", |event| {
        *event == SessionEvent::Joined
    })
    .await;
    let scene = Scene {
        server,
        session,
        picture,
    };
    let before = scene.mark();
    let asked = Instant::now();
    scene.perform(GameAction::Mount).await;

    within("the click after the join", async {
        while entity_clicks_since(&scene, before) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await;
    // For ADR-0034's record of how long a server takes to show a minecart.
    eprintln!(
        "the click came {:?} after the mount at the join",
        asked.elapsed()
    );
    scene.is_seated("the bot after its join").await;
    assert_eq!(
        entity_clicks_since(&scene, before),
        1,
        "{}",
        scene.report(before).await
    );
    scene.server.sees_rotation(NAME, -45.0, 20.0).await;
    scene
}

/// Seated, the bot leaves and joins again: the server has it in its
/// minecart from the start, as after a short reconnect. The action at that
/// join, as early as a mode's steps at start run, leaves it there: no
/// click, however long it looks for a minecart.
async fn stays_seated_through_a_join(scene: Scene, connector: &AzaleaConnector) -> Scene {
    let Scene {
        server,
        session,
        picture,
    } = scene;
    within("the seated bot's leaving", session.disconnect()).await;

    let (session, mut events) = connect(connector, &server, bot(1), offline(NAME)).await;
    wait_for(&mut events, "the bot's third join", |event| {
        *event == SessionEvent::Joined
    })
    .await;
    let scene = Scene {
        server,
        session,
        picture,
    };
    let before = scene.mark();
    scene.perform(GameAction::Mount).await;
    ticks_pass(&scene.session, PATIENCE_AND_MORE).await;

    scene.is_seated("the bot that joined seated").await;
    assert_eq!(
        entity_clicks_since(&scene, before),
        0,
        "{}",
        scene.report(before).await
    );
    scene
}

#[tokio::test]
async fn slow_mount_scenario() {
    let server = Server::start(Mode::Offline).await;
    let picture = Arc::new(Mutex::new(Picture::default()));
    let _evidence = Evidence(Arc::clone(&picture));
    // The container is published on 127.0.0.1, which only the offline
    // scenario checks (ADR-0019, S69).
    let connector = AzaleaConnector::new(&McConfig::default())
        .with_targets(TargetPolicy::Unchecked)
        .with_app_hook(watch(bot(1), &picture));
    let (session, mut events) = connect(&connector, &server, bot(1), offline(NAME)).await;
    wait_for(&mut events, "the bot's join", |event| {
        *event == SessionEvent::Joined
    })
    .await;
    let below = FLOOR - 1;
    server
        .rcon(&format!("fill -6 {below} -5 6 {below} 6 minecraft:stone"))
        .await;
    let scene = Scene {
        server,
        session,
        picture,
    };
    // The bot stands aside while the rail and the minecart appear.
    scene.is_moved_to("the bot's step aside", 3.5, 3.5).await;
    for command in [
        format!("setblock 0 {FLOOR} 0 minecraft:rail"),
        format!("summon minecraft:minecart 0.5 {FLOOR} 0.5 {{Tags:[\"cart\"]}}"),
    ] {
        scene.server.rcon(&command).await;
    }

    finds_no_minecart_out_of_reach(&scene).await;
    gets_in_from_beside_it_and_the_next_look_applies(&scene).await;
    stays_seated(&scene).await;
    let scene = gets_in_right_after_a_join(scene, &connector).await;
    let scene = stays_seated_through_a_join(scene, &connector).await;

    within("the teardown", scene.session.disconnect()).await;
    assert_eq!(connector.pool().live_threads(), 0);
}
