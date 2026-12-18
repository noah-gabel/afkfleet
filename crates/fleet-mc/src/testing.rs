//! Packets and frames for the unit tests of what a session's App does with
//! them, and a bot's connection to a peer on loopback, which reads what the
//! bot writes as a server would.

use core::time::Duration;
use std::io::{Cursor, Read as _};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use azalea::Identifier;
use azalea::app::App;
use azalea::bevy_tasks::{IoTaskPool, TaskPool};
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
use azalea::protocol::packets::ConnectionProtocol;
use azalea::protocol::packets::game::{
    ClientboundGamePacket, ClientboundLogin, ClientboundPlayerPosition, ClientboundRemoveEntities,
    ClientboundRespawn, ClientboundSetPassengers,
};
use azalea::registry::data::DimensionKind;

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
            ConnectionProtocol::Game,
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
