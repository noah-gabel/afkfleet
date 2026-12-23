//! The local listener a person's own client joins: on loopback alone, one client at a time.
//! It plays the server's part up to the game phase, then hands every packet to the hub.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use azalea::FormattedText;
use azalea::buf::{AzBuf, AzBufVar, Ctx};
use azalea::protocol::connect::Connection;
use azalea::protocol::packets::config::{
    ClientboundConfigPacket, ClientboundFinishConfiguration, ClientboundKeepAlive, ClientboundResourcePackPush,
    ServerboundConfigPacket, ServerboundResourcePack, s_resource_pack,
};
use azalea::protocol::packets::game::{ServerboundConfigurationAcknowledged, ServerboundGamePacket};
use azalea::protocol::packets::handshake::{
    ClientboundHandshakePacket, ServerboundHandshakePacket,
};
use azalea::protocol::packets::login::c_apply_options::ConnectionOpts;
use azalea::protocol::packets::login::{
    ClientboundLoginDisconnect, ClientboundLoginFinished, ServerboundLoginPacket,
};
use azalea::protocol::packets::status::c_status_response::{Players, Version};
use azalea::protocol::packets::status::{
    ClientboundPongResponse, ClientboundStatusResponse, ServerboundStatusPacket,
};
use azalea::protocol::packets::{ClientIntention, PROTOCOL_VERSION};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio::time::timeout;
use uuid::Uuid;

use crate::hub::Hub;
use crate::wire::{Meter, Raw, decode, encode, packet_id, spawn_writer};

pub const PORT: u16 = 25599;
const PATIENCE: Duration = Duration::from_secs(30);

pub async fn run(hub: Arc<Hub>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)).await.unwrap();
    let one = Arc::new(Mutex::new(()));
    loop {
        let (stream, _) = listener.accept().await.unwrap();
        stream.set_nodelay(true).unwrap();
        tokio::spawn(client(hub.clone(), stream, one.clone()));
    }
}

async fn client(hub: Arc<Hub>, stream: TcpStream, one: Arc<Mutex<()>>) -> Option<()> {
    let since = Instant::now();
    let mut conn = Connection::<ServerboundHandshakePacket, ClientboundHandshakePacket>::wrap(stream);
    let ServerboundHandshakePacket::Intention(intention) =
        timeout(PATIENCE, conn.read(Ctx::default())).await.ok()?.ok()?;
    if intention.intention == ClientIntention::Status {
        let mut conn = conn.status();
        while let Ok(Ok(packet)) = timeout(PATIENCE, conn.read(Ctx::default())).await {
            match packet {
                ServerboundStatusPacket::StatusRequest(_) => conn.write(Ctx::default(), ClientboundStatusResponse {
                    description: FormattedText::from(format!(
                        "{}'s session, held by its bot",
                        hub.with(|h| h.profile.name.clone())
                    )),
                    favicon: None,
                    players: Some(Players { max: 1, online: 0, sample: Vec::new() }),
                    version: Some(Version { name: "26.4.1".into(), protocol: PROTOCOL_VERSION }),
                    enforces_secure_chat: Some(false),
                    contact: None,
                }).await.ok()?,
                ServerboundStatusPacket::PingRequest(p) => {
                    conn.write(Ctx::default(), ClientboundPongResponse { time: p.time }).await.ok()?;
                }
            }
        }
        return None;
    }

    let mut conn = conn.login();
    let ServerboundLoginPacket::Hello(hello) =
        timeout(PATIENCE, conn.read(Ctx::default())).await.ok()?.ok()? else { return None };
    let refusal = if intention.protocol_version != PROTOCOL_VERSION {
        Some("This bot plays Minecraft 26.4.1.")
    } else {
        None
    };
    let guard = one.try_lock_owned().ok();
    if let Some(text) = refusal.or(guard.is_none().then_some("Somebody else is playing this bot.")) {
        let _ = conn.write(Ctx::default(), ClientboundLoginDisconnect { reason: FormattedText::from(text) }).await;
        return None;
    }
    println!("listener: a client that calls itself {} joins", hello.name);
    // The client is told it is the bot: its own name and its own UUID never reach the server.
    // No compression and no encryption on loopback.
    let (profile, session_id) = hub.with(|h| (h.profile.clone(), h.session_id));
    conn.write(Ctx::default(), ClientboundLoginFinished {
        game_profile: profile,
        session_id,
        options: ConnectionOpts { encryption: false, compression: false },
    }).await.ok()?;
    let ServerboundLoginPacket::LoginAcknowledged(_) =
        timeout(PATIENCE, conn.read(Ctx::default())).await.ok()?.ok()? else { return None };

    let (mut reader, writer) = conn.into_split_raw();
    let meter = Arc::new(Meter::default());
    let tx = spawn_writer(writer, meter.clone());
    let acknowledged = packet_id(&encode::<ServerboundGamePacket>(
        Ctx::default(),
        ServerboundConfigurationAcknowledged,
    ));
    'phases: loop {
        // The configuration phase.
        let packets = timeout(PATIENCE, hub.configuration()).await.ok()?;
        // The packs the client hasn't dealt with. The phase ends after its last word on them, as a
        // server's own does.
        let mut packs = BTreeSet::new();
        for raw in packets {
            if let Some(id) = pack_offered(&raw) {
                packs.insert(id);
            }
            tx.send(raw).ok()?;
        }
        let finish = encode::<ClientboundConfigPacket>(Ctx::default(), ClientboundFinishConfiguration);
        if packs.is_empty() {
            tx.send(finish.clone()).ok()?;
        } else {
            println!("listener: the client is offered {} resource packs and answers first", packs.len());
        }
        // A person reads the question, and the pack takes its time to load: the client hears from
        // us meanwhile, and answers.
        let keep = {
            let tx = tx.clone();
            tokio::spawn(async move {
                for id in 0.. {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    let _ = tx.send(encode::<ClientboundConfigPacket>(Ctx::default(), ClientboundKeepAlive { id }));
                }
            })
        };
        loop {
            let raw = match timeout(PATIENCE, reader.read()).await {
                Ok(Ok(raw)) => Raw::from(raw),
                other => {
                    // A client that refuses what it was sent says why on its own screen.
                    println!("listener: the client left in the configuration phase: {:?}", other.map(|read| read.err()));
                    keep.abort();
                    break 'phases;
                }
            };
            if let Some((id, word)) = pack_answered(&raw) {
                println!("listener: the client's word on a resource pack: {word}");
                if word != ACCEPTED && word != DOWNLOADED && packs.remove(&id) && packs.is_empty() {
                    tx.send(finish.clone()).ok()?;
                }
                continue;
            }
            match decode::<ServerboundConfigPacket>(Ctx::default(), &raw) {
                Ok(ServerboundConfigPacket::FinishConfiguration(_)) => break,
                Ok(packet) => println!("listener: in configuration the client says {}", short(&packet)),
                Err(e) => println!("listener: in configuration, not understood: {e}"),
            }
        }
        keep.abort();
        println!("listener: configuration done after {} ms, {} bytes", since.elapsed().as_millis(),
            meter.raw.load(Ordering::Relaxed));
        hub.client_ready(tx.clone(), since);

        // The game phase.
        let keep = {
            let hub = hub.clone();
            tokio::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    hub.keep_client_alive();
                }
            })
        };
        loop {
            let raw = match timeout(PATIENCE, reader.read()).await {
                Ok(Ok(raw)) => raw,
                other => {
                    println!("listener: the client's connection ended: {:?}", other.map(|read| read.err()));
                    keep.abort();
                    break 'phases;
                }
            };
            if packet_id(&raw) == acknowledged {
                keep.abort();
                break;
            }
            if !hub.client_packet(Raw::from(raw)) {
                keep.abort();
                break 'phases;
            }
        }
    }
    hub.client_gone();
    // The client reads our last word before its connection goes: a socket closed with something
    // unread takes back what it sent.
    drop(tx);
    let _ = timeout(Duration::from_secs(1), async { while reader.read().await.is_ok() {} }).await;
    println!("listener: the client is gone after {} s", since.elapsed().as_secs());
    drop(guard);
    Some(())
}

/// A client's words on a resource pack that aren't its last. azalea knows seven of the eight a
/// vanilla client has (the fifth, "downloaded", is missing) and so reads the last four wrongly.
const ACCEPTED: u32 = 3;
const DOWNLOADED: u32 = 4;

/// The pack a packet of the configuration phase offers, if it's one.
fn pack_offered(raw: &Raw) -> Option<Uuid> {
    let blank = ClientboundResourcePackPush { id: Uuid::nil(), url: String::new(), hash: String::new(), required: false, prompt: None };
    if packet_id(raw) != packet_id(&encode::<ClientboundConfigPacket>(Ctx::default(), blank)) {
        return None;
    }
    let mut cursor = Cursor::new(&raw[..]);
    u32::azalea_read_var(Ctx::default(), &mut cursor).ok()?;
    Uuid::azalea_read(Ctx::default(), &mut cursor).ok()
}

/// A client's word on a pack in the configuration phase, as the number it is on the wire.
fn pack_answered(raw: &Raw) -> Option<(Uuid, u32)> {
    let blank = ServerboundResourcePack { id: Uuid::nil(), action: s_resource_pack::Action::Accepted };
    if packet_id(raw) != packet_id(&encode::<ServerboundConfigPacket>(Ctx::default(), blank)) {
        return None;
    }
    let mut cursor = Cursor::new(&raw[..]);
    u32::azalea_read_var(Ctx::default(), &mut cursor).ok()?;
    Some((Uuid::azalea_read(Ctx::default(), &mut cursor).ok()?, u32::azalea_read_var(Ctx::default(), &mut cursor).ok()?))
}

fn short(packet: &impl std::fmt::Debug) -> String {
    let mut text = format!("{packet:?}");
    text.truncate(text.char_indices().nth(120).map_or(text.len(), |(at, _)| at));
    text
}
