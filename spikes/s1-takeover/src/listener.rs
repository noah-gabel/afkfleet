//! The local listener a person's own client joins: on loopback alone, one client at a time.
//! It plays the server's part up to the game phase, then hands every packet to the hub.

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use azalea::FormattedText;
use azalea::buf::Ctx;
use azalea::protocol::connect::Connection;
use azalea::protocol::packets::config::{
    ClientboundConfigPacket, ClientboundFinishConfiguration, ServerboundConfigPacket,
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
        for raw in packets {
            tx.send(raw).ok()?;
        }
        tx.send(encode::<ClientboundConfigPacket>(Ctx::default(), ClientboundFinishConfiguration)).ok()?;
        loop {
            let raw = match timeout(PATIENCE, reader.read()).await {
                Ok(Ok(raw)) => Raw::from(raw),
                other => {
                    // A client that refuses what it was sent says why on its own screen.
                    println!("listener: the client left in the configuration phase: {:?}", other.map(|read| read.err()));
                    break 'phases;
                }
            };
            match decode::<ServerboundConfigPacket>(Ctx::default(), &raw) {
                Ok(ServerboundConfigPacket::FinishConfiguration(_)) => break,
                Ok(packet) => println!("listener: in configuration the client says {}", short(&packet)),
                Err(e) => println!("listener: in configuration, not understood: {e}"),
            }
        }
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
            hub.client_packet(Raw::from(raw));
        }
    }
    hub.client_gone();
    println!("listener: the client is gone after {} s", since.elapsed().as_secs());
    drop(guard);
    Some(())
}

fn short(packet: &impl std::fmt::Debug) -> String {
    let mut text = format!("{packet:?}");
    text.truncate(text.char_indices().nth(120).map_or(text.len(), |(at, _)| at));
    text
}
