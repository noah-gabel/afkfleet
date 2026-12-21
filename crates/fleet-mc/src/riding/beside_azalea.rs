//! The riding plugin beside azalea's own code (ADR-0026): the packets a
//! vanilla 26.4 server sent, read through azalea's `read_packets` and
//! handled by its handlers, and azalea's movement systems, `send_position`
//! and the glide check among them, in the same game tick as the seat
//! keeping.
//!
//! **The packets are a vanilla server's bytes, never azalea's.** azalea's
//! writer packs a teleport's flags as its reader does, so a packet written
//! by azalea and read back can't show a reader that takes vanilla's flags
//! for others, as the release 0.17.0's did ([azalea-rs/azalea#412], fixed in
//! the pinned commit). The recorded ones are a vanilla 26.4
//! server's, at a bot's mount and dismount; the others are written here in
//! vanilla's layout (`ClientboundPlayerPositionPacket`: the teleport's ID,
//! the position, the velocity, the look, then the flags as one big-endian
//! int with vanilla's flag n at `1 << n`).
//!
//! [azalea-rs/azalea#412]: https://github.com/azalea-rs/azalea/issues/412

use std::io::Cursor;
use std::sync::{Arc, Mutex};

use azalea::ClientMovementState;
use azalea::app::App;
use azalea::buf::Ctx;
use azalea::connection::{ConnectionPlugin, RawConnection};
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::position::Vec3;
use azalea::core::tick::GameTick;
use azalea::ecs::entity::Entity;
use azalea::ecs::observer::On;
use azalea::entity::indexing::EntityIdIndex;
use azalea::entity::inventory::Inventory;
use azalea::entity::metadata::FallFlying;
use azalea::entity::{
    EntityBundle, EntityKindComponent, HasClientLoaded, Jumping, LocalEntity, LookDirection,
    Physics, PlayerAbilities, Position,
};
use azalea::movement::{LastSentInput, LastSentLookDirection, MovementPlugin};
use azalea::packet::config::ReceiveConfigPacketEvent;
use azalea::packet::game::SendGamePacketEvent;
use azalea::packet::login::ReceiveLoginPacketEvent;
use azalea::protocol::packets::ConnectionProtocol;
use azalea::protocol::packets::game::s_player_command::Action as PlayerCommand;
use azalea::protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket};
use azalea::protocol::read::deserialize_packet;
use azalea::protocol::write::serialize_packet;
use azalea::registry::builtin::{EntityKind, ItemKind};
use azalea::registry::item::ItemStack;
use azalea::world::WorldName;
use uuid::Uuid;

use super::{Riding, RidingPlugin};

/// The server's ID of the bot.
const BOT: MinecraftEntityId = MinecraftEntityId(14);
/// The server's ID of the minecart: 15 in the recorded dismount.
const CART: MinecraftEntityId = MinecraftEntityId(15);

/// Where the server had the minecart in the recording: summoned off a rail.
const CART_AT: Vec3 = Vec3::new(103.5, -60.0, 203.5);
/// Where it had the bot in the minecart, 0.4125 below it.
const SEAT: Vec3 = Vec3::new(103.5, -60.4125, 203.5);
/// Where it put the bot when it got out: a block north of the minecart.
const OUT: Vec3 = Vec3::new(103.5, -60.0, 202.5);
/// Where the bot looked all along.
const LOOK: (f32, f32) = (30.0, 10.0);

/// Vanilla 26.4's ID of `ClientboundPlayerPositionPacket`.
const PLAYER_POSITION: u8 = 74;
/// Vanilla 26.4's ID of `ClientboundSetPassengersPacket`.
const SET_PASSENGERS: u8 = 110;

/// Vanilla's flags of a teleport that keeps the look: `Y_ROT` and `X_ROT`.
const KEEPS_THE_LOOK: u32 = 0x18;
/// Vanilla's flags of a teleport relative on x alone, as `tp ~ <y> <z>`
/// sends: `X` and `DELTA_X`.
const RELATIVE_ON_X: u32 = 0x21;

/// The bytes of `hex`, whose spaces are only there to be read.
fn hex(hex: &str) -> Vec<u8> {
    let digits: Vec<u8> = hex.bytes().filter(u8::is_ascii_hexdigit).collect();
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// The teleport a vanilla 26.4 server sent when it put the bot into the
/// minecart (`ride … mount`): to the seat, keeping the bot's look.
fn recorded_mount() -> Vec<u8> {
    let mut packet = vec![PLAYER_POSITION];
    // The teleport's ID, the seat, no velocity, no turn, the flags.
    for part in [
        "2a",
        "4059e00000000000 c04e34cccccccccd 4069700000000000",
        &"00".repeat(24 + 8),
        "00000018",
    ] {
        packet.extend(hex(part));
    }
    packet
}

/// The teleport a vanilla 26.4 server sent when the bot got out
/// (`ride … dismount`): to [`OUT`], keeping the bot's look and its velocity.
/// Vanilla's flags `0x1f8`: `Y_ROT`, `X_ROT`, the three `DELTA_`s and
/// `ROTATE_DELTA`; the position is absolute.
fn recorded_dismount() -> Vec<u8> {
    let mut packet = vec![PLAYER_POSITION];
    // The teleport's ID, the place, no change of velocity, no turn, the
    // flags.
    for part in [
        "2b",
        "4059e00000000000 c04e000000000000 4069500000000000",
        &"00".repeat(24 + 8),
        "000001f8",
    ] {
        packet.extend(hex(part));
    }
    packet
}

/// A teleport in vanilla's layout: `id` (below 128, one byte), the position
/// `to`, no velocity, the look `look`, and vanilla's `flags`.
fn teleport(id: u8, to: Vec3, look: (f32, f32), flags: u32) -> Vec<u8> {
    let mut packet = vec![PLAYER_POSITION, id];
    for coordinate in [to.x, to.y, to.z, 0.0, 0.0, 0.0] {
        packet.extend(coordinate.to_be_bytes());
    }
    packet.extend(look.0.to_be_bytes());
    packet.extend(look.1.to_be_bytes());
    packet.extend(flags.to_be_bytes());
    packet
}

/// A vehicle's list of passengers in vanilla's layout, every ID below 128.
fn passengers(vehicle: MinecraftEntityId, riders: &[MinecraftEntityId]) -> Vec<u8> {
    let one_byte = |id: MinecraftEntityId| u8::try_from(id.0).unwrap();
    let mut packet = vec![
        SET_PASSENGERS,
        one_byte(vehicle),
        u8::try_from(riders.len()).unwrap(),
    ];
    packet.extend(riders.iter().copied().map(one_byte));
    packet
}

/// An App with azalea's packet reader, its movement plugin and the riding
/// plugin; a bot on foot at [`OUT`], looking [`LOOK`], that knows the
/// minecart at [`CART_AT`]; and what the bot sent, in order.
struct Scene {
    app: App,
    bot: Entity,
    cart: Entity,
    sent: Arc<Mutex<Vec<ServerboundGamePacket>>>,
}

impl Scene {
    fn new() -> Self {
        let mut scene = Self::azalea_alone();
        scene.app.add_plugins(RidingPlugin);
        scene
    }

    /// The scene without the riding plugin: azalea's own systems alone.
    fn azalea_alone() -> Self {
        let mut app = App::new();
        app.add_plugins((ConnectionPlugin, MovementPlugin))
            // What azalea's reader writes besides the game packets.
            .add_message::<ReceiveConfigPacketEvent>()
            .add_message::<ReceiveLoginPacketEvent>();
        let cart = app
            .world_mut()
            .spawn((
                Position::new(CART_AT),
                EntityKindComponent(EntityKind::Minecart),
            ))
            .id();
        let mut index = EntityIdIndex::default();
        index.insert(CART, cart);
        // What azalea gives every entity, as for a player of its own.
        let mut entity = EntityBundle::new(
            Uuid::nil(),
            BOT,
            OUT,
            EntityKind::Player,
            WorldName::new("minecraft:overworld"),
        );
        entity.direction = LookDirection::new(LOOK.0, LOOK.1);
        let bot = app
            .world_mut()
            .spawn((
                entity,
                LocalEntity,
                HasClientLoaded,
                index,
                LastSentLookDirection {
                    y_rot: LOOK.0,
                    x_rot: LOOK.1,
                },
                ClientMovementState::default(),
                RawConnection::new_networkless(ConnectionProtocol::Game),
            ))
            .id();
        let sent = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&sent);
        app.add_observer(move |sending: On<SendGamePacketEvent>| {
            seen.lock().unwrap().push(sending.event().packet.clone());
        });
        Self {
            app,
            bot,
            cart,
            sent,
        }
    }

    /// The bot after the recorded mount: in its seat, with a tick since.
    fn seated() -> Self {
        let mut scene = Self::new();
        scene.receives(&[recorded_mount(), passengers(CART, &[BOT])]);
        scene.tick();
        assert_eq!(scene.riding(), Some(Riding { vehicle: CART }));
        scene.sent.lock().unwrap().clear();
        scene
    }

    /// A frame in which the server sent `packets`, in order: azalea's reader
    /// reads them and its handlers apply them in `PreUpdate`, the plugin
    /// reads them in `Update`.
    fn receives(&mut self, packets: &[Vec<u8>]) {
        self.app
            .world_mut()
            .get_mut::<RawConnection>(self.bot)
            .unwrap()
            .injected_clientbound_packets
            .extend(
                packets
                    .iter()
                    .map(|packet| packet.clone().into_boxed_slice()),
            );
        self.app.update();
    }

    fn tick(&mut self) {
        self.app.world_mut().run_schedule(GameTick);
    }

    fn ticks(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.tick();
        }
    }

    /// The minecart moved to `to` in the bot's picture.
    fn cart_moves_to(&mut self, to: Vec3) {
        *self.app.world_mut().get_mut::<Position>(self.cart).unwrap() = Position::new(to);
    }

    fn riding(&self) -> Option<Riding> {
        self.app.world().get::<Riding>(self.bot).copied()
    }

    fn position(&self) -> Vec3 {
        **self.app.world().get::<Position>(self.bot).unwrap()
    }

    fn velocity(&self) -> Vec3 {
        self.app.world().get::<Physics>(self.bot).unwrap().velocity
    }

    /// Takes what the bot sent since the last call.
    fn sent(&self) -> Vec<ServerboundGamePacket> {
        core::mem::take(&mut *self.sent.lock().unwrap())
    }
}

/// The answers to teleports among `sent`: each one's ID, position and look.
fn answers(sent: &[ServerboundGamePacket]) -> Vec<(u32, Vec3, (f32, f32))> {
    sent.iter()
        .filter_map(|packet| match packet {
            ServerboundGamePacket::AcceptTeleportation(answer) => Some((
                answer.id,
                answer.position,
                (answer.direction.y_rot(), answer.direction.x_rot()),
            )),
            _ => None,
        })
        .collect()
}

/// The packets among `sent` that carry the bot's position.
fn positions(sent: &[ServerboundGamePacket]) -> Vec<&ServerboundGamePacket> {
    sent.iter()
        .filter(|packet| {
            matches!(
                packet,
                ServerboundGamePacket::MovePlayerPos(_)
                    | ServerboundGamePacket::MovePlayerPosRot(_)
            )
        })
        .collect()
}

fn close(a: Vec3, b: Vec3) -> bool {
    a.distance_squared_to(b) < 1e-18
}

// --- The mount, and a seated bot's teleports ---

/// 26.4's one answer to a teleport is `AcceptTeleportation`, which carries
/// the position and the look. A seated bot sends it once for the mount's
/// teleport and once for its moved minecart's, and no position at all: not
/// in 40 ticks of sitting, and not after either teleport (ADR-0026).
#[test]
fn a_seated_bot_answers_each_teleport_once_and_sends_no_position() {
    let mut scene = Scene::new();
    let moved_cart = CART_AT + Vec3::new(4.0, 0.0, 0.0);
    let moved_seat = moved_cart.up(-0.4125);

    scene.receives(&[recorded_mount(), passengers(CART, &[BOT])]);
    scene.ticks(40);
    let mounted = scene.sent();
    // The server moved the minecart, absolutely, and its rider with it.
    scene.cart_moves_to(moved_cart);
    scene.receives(&[teleport(43, moved_seat, (0.0, 0.0), KEEPS_THE_LOOK)]);
    scene.ticks(40);
    let moved = scene.sent();

    assert_eq!(answers(&mounted), [(42, SEAT, LOOK)]);
    assert!(positions(&mounted).is_empty(), "{mounted:?}");
    assert_eq!(answers(&moved), [(43, moved_seat, LOOK)]);
    assert!(positions(&moved).is_empty(), "{moved:?}");
    assert!(
        close(scene.position(), moved_seat),
        "{:?}",
        scene.position()
    );
}

/// A seated bot's teleport relative on one axis: the server moved the
/// minecart five blocks east with `tp ~5 <y> <z>`, and its rider with it,
/// relative on x (vanilla's `X` and `DELTA_X`, which the release 0.17.0 read
/// as `Z` and `DELTA_Z`: azalea-rs/azalea#412; the pinned commit reads them
/// right). Whatever azalea makes of the teleport, the bot is at its seat
/// again within the next tick, the seat being where the minecart is in the
/// bot's picture, and it sends no position.
#[test]
fn a_seated_bots_relative_teleport_leaves_it_at_its_seat_within_a_tick() {
    let mut scene = Scene::seated();
    let moved_cart = CART_AT + Vec3::new(5.0, 0.0, 0.0);

    scene.cart_moves_to(moved_cart);
    scene.receives(&[teleport(
        43,
        Vec3::new(5.0, SEAT.y, SEAT.z),
        (0.0, 0.0),
        RELATIVE_ON_X | KEEPS_THE_LOOK,
    )]);
    scene.tick();

    assert!(
        close(scene.position(), moved_cart.up(-0.4125)),
        "{:?}",
        scene.position()
    );
    let sent = scene.sent();
    assert!(positions(&sent).is_empty(), "{sent:?}");
}

// --- The dismount ---

/// The recorded dismount, as the server sent it: the passenger list without
/// the bot, then the teleport. The bot rides no more, it's where the server
/// put it, its velocity is kept, as vanilla's flags say, and it answered
/// once, with that position and its look.
///
/// **Red at the release 0.17.0 for azalea-rs/azalea#412 alone**
/// (<https://github.com/azalea-rs/azalea/issues/412>): it took vanilla's
/// flags `0x1f8` for `X`, `Y`, `Z`, `Y_ROT` and `X_ROT`, so it added the
/// position to the seat's, (207, −120.4125, 406), zeroed the velocity and
/// answered with that position. Green at the pinned commit, `d8efbb83a8`
/// (`fix RelativeMovements`), which reads every flag at vanilla's bit. A
/// seated bot's velocity is zero after the seat keeping, so the bot is given
/// one, a falling body's, to tell a kept velocity from a zeroed one.
#[test]
fn the_dismounts_teleport_puts_the_bot_where_the_server_has_it() {
    let mut scene = Scene::seated();
    let falling = Vec3::new(0.0, -0.0784, 0.0);
    scene
        .app
        .world_mut()
        .get_mut::<Physics>(scene.bot)
        .unwrap()
        .velocity = falling;

    scene.receives(&[passengers(CART, &[]), recorded_dismount()]);
    let answered = answers(&scene.sent());
    scene.tick();

    assert_eq!(
        (scene.riding(), scene.position(), scene.velocity(), answered),
        (None, OUT, falling, vec![(43, OUT, LOOK)])
    );
}

/// The answer to the server's own teleport after that dismount, in which it
/// put the bot at [`OUT`] once more, absolutely: the bytes are those a
/// vanilla 26.4 server took from a bot (the teleport's ID, the position,
/// the look), after the packet's ID.
#[test]
fn the_answer_to_a_teleport_is_the_bytes_a_vanilla_server_took() {
    let mut scene = Scene::new();

    scene.receives(&[teleport(44, OUT, LOOK, 0)]);

    let sent = scene.sent();
    let [ServerboundGamePacket::AcceptTeleportation(answer)] = sent.as_slice() else {
        panic!("not one answer: {sent:?}");
    };
    let written = serialize_packet(
        Ctx::default(),
        &ServerboundGamePacket::AcceptTeleportation(answer.clone()),
    )
    .unwrap();
    assert_eq!(
        written.get(1..),
        Some(
            hex("2c 4059e00000000000 c04e000000000000 4069500000000000 41f00000 41200000")
                .as_slice()
        )
    );
}

/// azalea writes a teleport's flags back as its reader took them, so a
/// vanilla server's flags come back whole, byte for byte: what the slow
/// riding scenario reports as the flags the server sent. The release 0.17.0
/// lost vanilla's `ROTATE_DELTA` (`0x100`) there, so the dismount's `0x1f8`
/// came back as `0xf8` (azalea-rs/azalea#412); the pinned commit keeps it.
#[test]
fn azaleas_writer_gives_back_a_vanilla_servers_flags() {
    let relative_on_x = teleport(45, OUT, LOOK, RELATIVE_ON_X | KEEPS_THE_LOOK);
    let all_relative = teleport(46, Vec3::ZERO, (0.0, 0.0), 0xff);
    let given_back = |bytes: &[u8]| {
        let packet: ClientboundGamePacket =
            deserialize_packet(Ctx::default(), &mut Cursor::new(bytes)).unwrap();
        let written = serialize_packet(Ctx::default(), &packet).unwrap();
        (
            written.as_ref() == bytes,
            u32::from_be_bytes(
                written
                    .get(written.len() - 4..)
                    .unwrap()
                    .try_into()
                    .unwrap(),
            ),
        )
    };

    let flags = [
        given_back(&recorded_mount()),
        given_back(&recorded_dismount()),
        given_back(&relative_on_x),
        given_back(&all_relative),
    ];

    assert_eq!(
        flags,
        [(true, 0x18), (true, 0x1f8), (true, 0x39), (true, 0xff)]
    );
}

// --- No glide from a seat, nor from a jump in the air ---

/// The chest slot of the player's inventory menu.
const CHEST: usize = 6;

/// Puts an elytra on the bot, holds its jump key down after a tick in which
/// it was up, and has it in the air, as azalea's physics have a seated bot:
/// the block its seat reaches into doesn't hold a body already inside it.
fn wears_an_elytra_and_jumps(scene: &mut Scene) {
    let mut inventory = Inventory::default();
    *inventory.inventory_menu.slot_mut(CHEST).unwrap() = ItemStack::new(ItemKind::Elytra, 1);
    let bot = scene.bot;
    let world = scene.app.world_mut();
    world.entity_mut(bot).insert((
        inventory,
        PlayerAbilities::default(),
        FallFlying(false),
        Jumping(true),
        LastSentInput::default(),
    ));
    world.get_mut::<Physics>(bot).unwrap().set_on_ground(false);
}

/// Whether the bot glides, and how many times it told the server it starts
/// to, over `ticks` ticks.
fn glides_after(scene: &mut Scene, ticks: usize) -> (bool, usize) {
    scene.sent();
    scene.ticks(ticks);
    let started = scene
        .sent()
        .iter()
        .filter(|packet| {
            matches!(
                packet,
                ServerboundGamePacket::PlayerCommand(command)
                    if command.action == PlayerCommand::StartFallFlying
            )
        })
        .count();
    let gliding = **scene.app.world().get::<FallFlying>(scene.bot).unwrap();
    (gliding, started)
}

/// What the tests below hold still: azalea alone starts a glide for a bot
/// on foot in the air with an elytra on when its jump key goes down, as a
/// player's client does. Until P17.20 the riding plugin left that to
/// azalea; the next test holds that it no longer does.
#[test]
fn azalea_alone_starts_a_glide_for_a_bot_on_foot_in_the_air() {
    let mut scene = Scene::azalea_alone();
    wears_an_elytra_and_jumps(&mut scene);

    assert_eq!(glides_after(&mut scene, 5), (true, 1));
}

/// A jump that goes down in the air reaches azalea when a step mode jumps
/// (its `Client::jump`), and a glide reads no key. The riding plugin holds
/// azalea's glide check off for it, as for a passenger, by the rule a
/// script's jump is held back by (`glide::in_the_air`; P17.20).
#[test]
fn a_bot_on_foot_in_the_air_starts_no_glide_with_an_elytra_on_and_the_jump_key_down() {
    let mut scene = Scene::new();
    wears_an_elytra_and_jumps(&mut scene);

    assert_eq!(glides_after(&mut scene, 5), (false, 0));
}

/// What fleet-mc's glide guard is for: azalea alone, without the riding
/// plugin, starts a glide for a bot the server has as a passenger, as its
/// glide check doesn't ask (`TODO: && !isPassenger()`). This fails on the
/// day azalea's `can_start_fall_flying` asks about passengers: then
/// `glide.rs`'s passenger part can go, and `Riding` stays for the seat.
#[test]
fn azalea_alone_starts_a_glide_for_a_passenger() {
    let mut scene = Scene::azalea_alone();
    scene.receives(&[recorded_mount(), passengers(CART, &[BOT])]);
    scene.tick();
    wears_an_elytra_and_jumps(&mut scene);

    assert_eq!(glides_after(&mut scene, 5), (true, 1));
}

/// The same for a bot in lava whose jump is down: azalea alone starts a
/// glide, as its glide check leaves out a bot in water but not one in
/// lava. This fails on the day azalea's `can_start_fall_flying` asks about
/// lava: then `glide.rs`'s lava part can go.
#[test]
fn azalea_alone_starts_a_glide_for_a_bot_in_lava_whose_jump_is_down() {
    let mut scene = Scene::azalea_alone();
    wears_an_elytra_and_jumps(&mut scene);
    scene
        .app
        .world_mut()
        .get_mut::<Physics>(scene.bot)
        .unwrap()
        .lava_fluid_height = 0.4;

    assert_eq!(glides_after(&mut scene, 5), (true, 1));
}

/// A passenger can't glide (vanilla's `canGlide` asks `!isPassenger()`).
/// azalea 0.17.0's glide check leaves that out, so a seated bot with an
/// elytra on started one when its jump key went down, and told the server.
#[test]
fn a_seated_bot_starts_no_glide_with_an_elytra_on_and_the_jump_key_down() {
    let mut scene = Scene::seated();
    wears_an_elytra_and_jumps(&mut scene);

    assert_eq!(glides_after(&mut scene, 5), (false, 0));
    assert!(
        !scene
            .app
            .world()
            .get::<Physics>(scene.bot)
            .unwrap()
            .on_ground(),
        "the bot's own physics are as azalea left them"
    );
}
