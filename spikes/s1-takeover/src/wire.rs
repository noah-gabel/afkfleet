//! Raw packets (a varint ID and the body, uncompressed), and the two legs' sockets.

use std::io::Cursor;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use azalea::auth::game_profile::GameProfile;
use azalea::buf::{AzBufVar, Ctx};
use azalea::protocol::connect::{Connection, RawReadConnection, RawWriteConnection};
use azalea::protocol::packets::handshake::ServerboundIntention;
use azalea::protocol::packets::login::c_apply_options::PendingConnectionOpts;
use azalea::protocol::packets::login::{
    ClientboundLoginPacket, ServerboundHello, ServerboundLoginAcknowledged,
    ServerboundOptionsApplied,
};
use azalea::protocol::packets::{ClientIntention, PROTOCOL_VERSION, Packet, ProtocolPacket};
use azalea::protocol::read::deserialize_packet;
use azalea::protocol::write::{encode_to_network_packet, serialize_packet};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;
use uuid::Uuid;

/// One packet as the protocol has it: a varint ID, then the body.
pub type Raw = Arc<[u8]>;

pub fn encode<P: ProtocolPacket + std::fmt::Debug>(ctx: Ctx<'_>, packet: impl Packet<P>) -> Raw {
    Arc::from(serialize_packet(ctx, &packet.into_variant()).unwrap())
}

pub fn decode<P: ProtocolPacket + std::fmt::Debug>(ctx: Ctx<'_>, raw: &[u8]) -> Result<P, String> {
    let mut cursor = Cursor::new(raw);
    let packet = deserialize_packet::<P>(ctx, &mut cursor).map_err(|e| format!("{e}"))?;
    let left = raw.len() as u64 - cursor.position();
    if left > 0 {
        return Err(format!("{} left {left} bytes unread", packet.name()));
    }
    Ok(packet)
}

pub fn packet_id(raw: &[u8]) -> u32 {
    u32::azalea_read_var(Ctx::default(), &mut Cursor::new(raw)).unwrap()
}

/// How many bytes `raw` takes on the wire, framed and compressed.
pub fn wire_len(raw: &[u8], threshold: Option<u32>) -> usize {
    encode_to_network_packet(Ctx::default(), raw, threshold, &mut None).len()
}

/// What the offline login gave us.
pub struct Joined {
    pub reader: RawReadConnection,
    pub writer: RawWriteConnection,
    pub profile: GameProfile,
    pub session_id: Uuid,
    /// The login packets the server sent, by name, to mirror its order.
    pub login_order: Vec<String>,
}

/// Connects, logs in with an offline account and stops where the configuration begins. The
/// build would do the same with `Account::join_from_key_packet` for an online account.
pub async fn login(address: SocketAddr, name: &str) -> Joined {
    assert!(address.ip().is_loopback(), "the spike talks to loopback alone");
    let mut conn = Connection::new(&address).await.unwrap();
    conn.write(
        Ctx::default(),
        ServerboundIntention {
            protocol_version: PROTOCOL_VERSION,
            hostname: address.ip().to_string(),
            port: address.port(),
            intention: ClientIntention::Login,
        },
    )
    .await
    .unwrap();
    let mut conn = conn.login();
    let profile_id = azalea::protocol::account::Account::offline(name).uuid();
    conn.write(
        Ctx::default(),
        ServerboundHello {
            name: name.to_owned(),
            profile_id,
        },
    )
    .await
    .unwrap();
    let mut pending = PendingConnectionOpts::default();
    let mut login_order = Vec::new();
    loop {
        let packet = conn.read(Ctx::default()).await.unwrap();
        login_order.push(format!("{}: {packet:?}", packet.name()));
        match packet {
            ClientboundLoginPacket::SetupCompression(p) => {
                pending.set_compression_threshold(p.compression_threshold);
            }
            ClientboundLoginPacket::ApplyOptions(p) => {
                conn.write(Ctx::default(), ServerboundOptionsApplied)
                    .await
                    .unwrap();
                conn.apply_opts(&p.options, &pending);
            }
            ClientboundLoginPacket::LoginFinished(p) => {
                conn.write(Ctx::default(), ServerboundLoginAcknowledged)
                    .await
                    .unwrap();
                conn.apply_opts(&p.options, &pending);
                let (reader, writer) = conn.into_split_raw();
                return Joined {
                    reader,
                    writer,
                    profile: p.game_profile,
                    session_id: p.session_id,
                    login_order,
                };
            }
            other => panic!("the login can't go on after {other:?}"),
        }
    }
}

/// Tries to join where it should be refused, and answers why it was.
pub async fn refused(address: SocketAddr, name: &str) -> Option<String> {
    let mut conn = Connection::new(&address).await.ok()?;
    let intention = ClientIntention::Login;
    let hostname = address.ip().to_string();
    conn.write(Ctx::default(), ServerboundIntention { protocol_version: PROTOCOL_VERSION, hostname, port: address.port(), intention })
        .await
        .ok()?;
    let mut conn = conn.login();
    conn.write(Ctx::default(), ServerboundHello { name: name.to_owned(), profile_id: Uuid::from_u128(5) }).await.ok()?;
    match conn.read(Ctx::default()).await.ok()? {
        ClientboundLoginPacket::LoginDisconnect(p) => Some(p.reason.to_string()),
        _ => None,
    }
}

/// Bytes on the wire, so the join and the relay can be measured.
#[derive(Default)]
pub struct Meter {
    pub packets: AtomicU64,
    pub raw: AtomicU64,
    pub wire: AtomicU64,
}

/// Writes every packet sent on the returned channel, in order, until the socket closes or the
/// channel does. Everything that waits goes out in one write.
pub fn spawn_writer(mut writer: RawWriteConnection, meter: Arc<Meter>) -> mpsc::UnboundedSender<Raw> {
    let (tx, mut rx) = mpsc::unbounded_channel::<Raw>();
    tokio::spawn(async move {
        let mut buffer = Vec::new();
        while let Some(first) = rx.recv().await {
            let mut next = Some(first);
            buffer.clear();
            while let Some(raw) = next {
                let before = buffer.len();
                buffer.extend(encode_to_network_packet(
                    Ctx::default(),
                    &raw,
                    writer.compression_threshold,
                    &mut writer.enc_cipher,
                ));
                meter.packets.fetch_add(1, Ordering::Relaxed);
                meter.raw.fetch_add(raw.len() as u64, Ordering::Relaxed);
                meter
                    .wire
                    .fetch_add((buffer.len() - before) as u64, Ordering::Relaxed);
                next = rx.try_recv().ok();
            }
            if writer.write_stream.write_all(&buffer).await.is_err() {
                break;
            }
        }
        let _ = writer.write_stream.shutdown().await;
    });
    tx
}
