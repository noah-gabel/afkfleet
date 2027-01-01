//! Packets and frames for the unit tests of what a session's App does with
//! them, a bot's connection to a peer on loopback, which reads what the bot
//! writes as a server would, a job run on a host thread, and texts azalea
//! can't read in a server's packets.

use core::time::Duration;
use std::io::{Cursor, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use azalea::app::App;
use azalea::bevy_tasks::{IoTaskPool, TaskPool};
use azalea::buf::AzBuf as _;
use azalea::buf::Ctx;
use azalea::connection::RawConnection;
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::game_type::{GameMode, OptionalGameType};
use azalea::core::position::Vec3;
use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::LookDirection;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::common::movements::{PositionMoveRotation, RelativeMovements};
use azalea::protocol::common::player_spawn_info::CommonPlayerSpawnInfo;
use azalea::protocol::connect::{RawReadConnection, RawWriteConnection};
use azalea::protocol::packets::game::{
    ClientboundGamePacket, ClientboundLogin, ClientboundPlayerPosition, ClientboundRemoveEntities,
    ClientboundRespawn, ClientboundSetPassengers,
};
use azalea::protocol::packets::{ConnectionProtocol, ProtocolPacket};
use azalea::protocol::read::deserialize_packet;
use azalea::protocol::write::serialize_packet;
use azalea::registry::data::DimensionKind;
use azalea::registry::holder::default::VANILLA_REGISTRIES;
use azalea::{FormattedText, Identifier};

/// What a Login and a Respawn say about the world, for `dimension`.
fn spawn_info(dimension: &str) -> CommonPlayerSpawnInfo {
    CommonPlayerSpawnInfo {
        dimension_type: DimensionKind::Overworld,
        dimension: Identifier::new(dimension),
        game_type: GameMode::Survival,
        previous_game_type: OptionalGameType(None),
        is_flat: true,
        last_death_location: None,
        portal_cooldown: 0,
        sea_level: 63,
    }
}

/// A Login packet for the bot with the server's ID `bot`.
pub(crate) fn login(bot: MinecraftEntityId) -> ClientboundGamePacket {
    ClientboundGamePacket::Login(ClientboundLogin {
        entity_id: bot,
        hardcore: false,
        levels: vec![Identifier::new("minecraft:overworld")],
        max_players: 20,
        chunk_radius: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        common: spawn_info("minecraft:overworld"),
        enforces_secure_chat: false,
        online_mode: false,
    })
}

/// A Respawn packet into the nether.
pub(crate) fn respawn() -> ClientboundGamePacket {
    ClientboundGamePacket::Respawn(ClientboundRespawn {
        common: spawn_info("minecraft:the_nether"),
        data_to_keep: 0,
    })
}

/// A server teleport of the bot to `to`, absolute.
pub(crate) fn teleport(to: Vec3) -> ClientboundGamePacket {
    ClientboundGamePacket::PlayerPosition(ClientboundPlayerPosition {
        id: 1,
        change: PositionMoveRotation {
            pos: to,
            delta: Vec3::ZERO,
            look_direction: LookDirection::default(),
        },
        relative: RelativeMovements::all_absolute(),
    })
}

/// A vehicle's list of passengers.
pub(crate) fn passengers(
    vehicle: MinecraftEntityId,
    passengers: &[MinecraftEntityId],
) -> ClientboundGamePacket {
    ClientboundGamePacket::SetPassengers(ClientboundSetPassengers {
        vehicle,
        passengers: passengers.to_vec(),
    })
}

/// The server removed these entities.
pub(crate) fn removed(entities: &[MinecraftEntityId]) -> ClientboundGamePacket {
    ClientboundGamePacket::RemoveEntities(ClientboundRemoveEntities {
        entity_ids: entities.to_vec(),
    })
}

/// Hands `packet` to the App as received by `entity`, as azalea does in
/// `PreUpdate`; the next `update` reads it.
pub(crate) fn receive(app: &mut App, entity: Entity, packet: ClientboundGamePacket) {
    app.world_mut().write_message(ReceiveGamePacketEvent {
        entity,
        packet: Arc::new(packet),
    });
}

/// A bot's game connection to a peer on loopback, so a test reads what the
/// bot writes as a server would: each packet whole, in order, unencrypted
/// and uncompressed.
///
/// azalea's writer task runs on its IO pool and writes to a tokio socket,
/// whose readiness comes from a tokio runtime's driver: the wire keeps one
/// running on a thread of its own until it's dropped. The peer is a std
/// socket. Real time, as for every test over a real socket: each read is
/// bounded by [`Wire::WITHIN`], which only runs out when a test fails.
pub(crate) struct Wire {
    peer: TcpStream,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    driver: Option<JoinHandle<()>>,
}

impl Wire {
    /// The bound of a read that only runs out when a test fails.
    const WITHIN: Duration = Duration::from_secs(5);
    /// A packet nothing sends, which [`Wire::written`] writes last.
    const MARKER: [u8; 3] = [0x7f, 0xa5, 0x5a];
    /// More packets than any test writes before the marker.
    const MOST: usize = 64;

    /// Gives `bot` in `world` a game connection to a new peer.
    pub(crate) fn connect(world: &mut World, bot: Entity) -> Self {
        Self::connect_in(world, bot, ConnectionProtocol::Game)
    }

    /// [`connect`](Self::connect), with the connection in `phase`.
    pub(crate) fn connect_in(world: &mut World, bot: Entity, phase: ConnectionProtocol) -> Self {
        IoTaskPool::get_or_init(TaskPool::new);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(Self::WITHIN)).unwrap();
        client.set_nonblocking(true).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .build()
            .unwrap();
        let client = {
            let _inside = runtime.enter();
            tokio::net::TcpStream::from_std(client).unwrap()
        };
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let driver = thread::spawn(move || {
            runtime.block_on(async {
                let _ = stopped.await;
            });
        });
        let (read_stream, write_stream) = client.into_split();
        world.entity_mut(bot).insert(RawConnection::new(
            RawReadConnection {
                read_stream,
                buffer: Cursor::new(Vec::new()),
                compression_threshold: None,
                dec_cipher: None,
            },
            RawWriteConnection {
                write_stream,
                compression_threshold: None,
                enc_cipher: None,
            },
            phase,
        ));
        Self {
            peer,
            stop: Some(stop),
            driver: Some(driver),
        }
    }

    /// The packets `bot` wrote since the last call, each with its ID and
    /// without its length. The bot writes a marker last, through the same
    /// connection, and the peer reads up to it: azalea writes in order, so
    /// nothing written is missed, and nothing more is waited for.
    pub(crate) fn written(&mut self, world: &mut World, bot: Entity) -> Vec<Vec<u8>> {
        world
            .get_mut::<RawConnection>(bot)
            .unwrap()
            .net_conn()
            .unwrap()
            .write_raw(Ctx::default(), &Self::MARKER)
            .unwrap();
        let mut written = Vec::new();
        for _ in 0..Self::MOST {
            let packet = self.next_packet();
            if packet == Self::MARKER {
                return written;
            }
            written.push(packet);
        }
        panic!(
            "more than {} packets before the marker: {written:?}",
            Self::MOST
        );
    }

    /// Sends the bot `packets` as a server does, each with its ID and
    /// without its length.
    pub(crate) fn send(&mut self, packets: &[Vec<u8>]) {
        let mut frames = Vec::new();
        for packet in packets {
            let mut left = packet.len();
            while left > 0x7f {
                frames.push(u8::try_from(left & 0x7f).unwrap() | 0x80);
                left >>= 7;
            }
            frames.push(u8::try_from(left).unwrap());
            frames.extend_from_slice(packet);
        }
        self.peer.write_all(&frames).unwrap();
    }

    /// The server ends the connection.
    pub(crate) fn hang_up(&mut self) {
        self.peer.shutdown(std::net::Shutdown::Both).unwrap();
    }

    /// Stops the runtime that drives the bot's socket: its next write
    /// fails, and azalea's writer task ends.
    pub(crate) fn cut(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(driver) = self.driver.take() {
            driver.join().unwrap();
        }
    }

    /// The next packet from the bot: a `VarInt` length, then that many bytes.
    fn next_packet(&mut self) -> Vec<u8> {
        let mut length = 0_usize;
        for shift in (0..35).step_by(7) {
            let mut byte = [0];
            self.peer
                .read_exact(&mut byte)
                .expect("the bot wrote nothing more within the bound");
            length |= usize::from(byte[0] & 0x7f) << shift;
            if byte[0] & 0x80 == 0 {
                let mut packet = vec![0; length];
                self.peer
                    .read_exact(&mut packet)
                    .expect("the bot's packet ended early");
                return packet;
            }
        }
        panic!("a length longer than five bytes");
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        self.cut();
    }
}

/// Runs `job` on a host thread of fleet-mc's own pool, where a session's
/// packets are read, and returns what it gave. The wait is the job's
/// timeout, which only runs out when a test fails.
pub(crate) fn on_a_host_thread<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> T {
    let pool = crate::host::McHostPool::new(&crate::McConfig {
        job_timeout: Duration::from_secs(10),
        ..crate::McConfig::default()
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let host = pool
            .spawn("018bcfe5-6800-7bab-abab-abababababab".parse().unwrap())
            .unwrap();
        let output = host
            .run(move || async move { job() })
            .await
            .expect("the host thread answered within the bound");
        host.shutdown().await;
        output
    })
}

/// NBT's tag type that ends a compound.
const END: u8 = 0;
/// NBT's tag type of an int.
const INT: u8 = 3;
/// NBT's tag type of a text.
const STRING: u8 = 8;
/// NBT's tag type of a list.
const LIST: u8 = 9;
/// NBT's tag type of a compound.
const COMPOUND: u8 = 10;

/// A named entry's header in a compound: its tag type and its name.
fn entry(bytes: &mut Vec<u8>, tag: u8, name: &str) {
    bytes.push(tag);
    bytes.extend_from_slice(&u16::try_from(name.len()).unwrap().to_be_bytes());
    bytes.extend_from_slice(name.as_bytes());
}

/// A text entry in a compound.
fn string(bytes: &mut Vec<u8>, name: &str, value: &str) {
    entry(bytes, STRING, name);
    bytes.extend_from_slice(&u16::try_from(value.len()).unwrap().to_be_bytes());
    bytes.extend_from_slice(value.as_bytes());
}

/// A list entry in a compound that holds one compound, whose entries
/// come next.
fn list_of_one_compound(bytes: &mut Vec<u8>, name: &str) {
    entry(bytes, LIST, name);
    bytes.push(COMPOUND);
    bytes.extend_from_slice(&1_i32.to_be_bytes());
}

/// How a text holds the next one in a chain.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Nesting {
    /// `{"text":"x","extra":[next]}`
    Extra,
    /// `{"translate":"%s","with":[next]}`, the last `{"translate":"x"}`
    With,
    /// `{"text":"x","hover_event":{"action":"show_text","value":next}}`
    HoverEvent,
}

/// A text as network NBT whose top component holds `nested` more, each
/// held by the one before as `nesting` says, written byte by byte as a
/// server sends it.
pub(crate) fn text_chain(nesting: Nesting, nested: usize) -> Vec<u8> {
    let mut bytes = vec![COMPOUND];
    for _ in 0..nested {
        match nesting {
            Nesting::Extra => {
                string(&mut bytes, "text", "x");
                list_of_one_compound(&mut bytes, "extra");
            }
            Nesting::With => {
                string(&mut bytes, "translate", "%s");
                list_of_one_compound(&mut bytes, "with");
            }
            Nesting::HoverEvent => {
                string(&mut bytes, "text", "x");
                entry(&mut bytes, COMPOUND, "hover_event");
                string(&mut bytes, "action", "show_text");
                entry(&mut bytes, COMPOUND, "value");
            }
        }
    }
    match nesting {
        Nesting::Extra | Nesting::HoverEvent => string(&mut bytes, "text", "x"),
        Nesting::With => string(&mut bytes, "translate", "x"),
    }
    // Each component closes, and so does each hover event around one.
    let closes = match nesting {
        Nesting::Extra | Nesting::With => nested + 1,
        Nesting::HoverEvent => nested * 2 + 1,
    };
    bytes.extend(core::iter::repeat_n(END, closes));
    bytes
}

/// A text a vanilla 26.4.1 server writes and its client shows. azalea at the
/// pinned commit reads the first two and neither icon (`events::pins`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Written {
    /// `{"text":"x"}`, which azalea reads.
    Plain,
    /// `{"text":"x","shadow_color":-16777216}`: a black shadow. The colour
    /// is an ARGB number in a signed int, so one with an alpha of 128 or
    /// more is negative.
    DarkShadow,
    /// `{"sprite":"minecraft:block/stone"}`: an icon.
    Sprite,
    /// `{"player":{"name":"AfkBot2"}}`: a player's head as an icon.
    Head,
}

impl Written {
    /// The text as network NBT.
    pub(crate) fn nbt(self) -> Vec<u8> {
        let mut bytes = vec![COMPOUND];
        match self {
            Self::Plain => string(&mut bytes, "text", "x"),
            Self::DarkShadow => {
                string(&mut bytes, "text", "x");
                dark_shadow(&mut bytes);
            }
            Self::Sprite => string(&mut bytes, "sprite", "minecraft:block/stone"),
            Self::Head => {
                entry(&mut bytes, COMPOUND, "player");
                string(&mut bytes, "name", "AfkBot2");
                bytes.push(END);
            }
        }
        bytes.push(END);
        bytes
    }
}

/// A black shadow's entry in a text's compound.
fn dark_shadow(bytes: &mut Vec<u8>) {
    entry(bytes, INT, "shadow_color");
    bytes.extend_from_slice(&(-16_777_216_i32).to_be_bytes());
}

/// How a server dresses a text whose key says what it is.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Dress {
    /// Not at all.
    Plain,
    /// With a black shadow, as [`Written::DarkShadow`]'s.
    DarkShadow,
    /// With an icon as a sibling, [`Written::Sprite`]: azalea reads neither
    /// the icon nor the text that holds it.
    Icon,
}

/// `{"translate":key}` as network NBT, dressed as `dress` says.
pub(crate) fn translation(key: &str, dress: Dress) -> Vec<u8> {
    let mut bytes = vec![COMPOUND];
    string(&mut bytes, "translate", key);
    match dress {
        Dress::Plain => {}
        Dress::DarkShadow => dark_shadow(&mut bytes),
        Dress::Icon => {
            list_of_one_compound(&mut bytes, "extra");
            // The list's compound stands without a type of its own.
            bytes.extend_from_slice(&Written::Sprite.nbt()[1..]);
        }
    }
    bytes.push(END);
    bytes
}

/// Stands in a packet where [`sent_with`] puts a text.
pub(crate) fn mark() -> FormattedText {
    FormattedText::from("the text's place")
}

/// `packet` as a server sends it, its ID first.
pub(crate) fn sent<P: ProtocolPacket + core::fmt::Debug>(packet: &P) -> Vec<u8> {
    serialize_packet(Ctx::new(&*VANILLA_REGISTRIES), packet)
        .unwrap()
        .into()
}

/// `packet` as a server sends it, its ID first, with `text` (network NBT)
/// in every place of [`mark`].
pub(crate) fn sent_with<P: ProtocolPacket + core::fmt::Debug>(packet: &P, text: &[u8]) -> Vec<u8> {
    let ctx = Ctx::new(&*VANILLA_REGISTRIES);
    let mut place = Vec::new();
    mark().azalea_write(ctx, &mut place).unwrap();
    let bytes = serialize_packet(ctx, packet).unwrap();
    let mut rest = &bytes[..];
    let mut sent = Vec::new();
    while let Some(at) = rest.windows(place.len()).position(|bytes| bytes == place) {
        sent.extend_from_slice(&rest[..at]);
        sent.extend_from_slice(text);
        rest = &rest[at + place.len()..];
    }
    assert!(!sent.is_empty(), "no place for a text in {packet:?}");
    sent.extend_from_slice(rest);
    sent
}

/// A packet's `bytes` read as azalea's connection reads them, or why it
/// can't: then azalea drops the packet whole, with a line in its log, and
/// nothing else of the session hears of it.
pub(crate) fn read_as_azalea<P: ProtocolPacket + core::fmt::Debug>(
    bytes: &[u8],
) -> Result<P, String> {
    deserialize_packet(Ctx::new(&*VANILLA_REGISTRIES), &mut Cursor::new(bytes))
        .map_err(|error| error.to_string())
}
