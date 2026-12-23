//! The stand-in for a person's client: a second azalea client that joins the listener over a
//! real socket. Every packet it's sent is also decoded here, one by one, and what doesn't
//! decode to its last byte is kept.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use azalea::Client;
use azalea::buf::Ctx;
use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::protocol::packets::ProtocolPacket;
use azalea::protocol::packets::config::ClientboundConfigPacket;
use azalea::protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket, ServerboundPingRequest};
use azalea::registry::holder::Registries;
use tokio::sync::mpsc;

use crate::bot::{self, Link};
use crate::wire::{Meter, Raw, decode, encode, login, spawn_writer};

#[derive(Default)]
pub struct Tap {
    pub registries: Registries,
    pub game: bool,
    pub got: BTreeMap<String, (u32, usize)>,
    pub failed: BTreeMap<String, u32>,
    /// Every packet in the order it came, by name, up to a bound.
    pub order: Vec<String>,
    pub login_at: Option<Instant>,
    pub chunks_at: Option<Instant>,
    pub loaded_at: Option<Instant>,
    pub chat: Vec<String>,
    pub teleports: u32,
    pub disconnect: Option<String>,
    pings: HashMap<u64, Instant>,
    pub rtt_us: Vec<u64>,
}

pub struct Direct {
    inbound: Mutex<VecDeque<Raw>>,
    out: mpsc::UnboundedSender<Raw>,
    pub tap: Mutex<Tap>,
    pub since: Instant,
    pub closed: Mutex<bool>,
}

impl Direct {
    fn receive(&self, raw: Raw) {
        let mut tap = self.tap.lock().unwrap();
        let now = Instant::now();
        let (name, failed) = if tap.game {
            match decode::<ClientboundGamePacket>(Ctx::new(&tap.registries), &raw) {
                Ok(packet) => {
                    match &packet {
                        ClientboundGamePacket::Login(_) => tap.login_at = Some(now),
                        ClientboundGamePacket::LevelChunkWithLight(_) => tap.chunks_at = Some(now),
                        ClientboundGamePacket::PlayerPosition(_) => tap.teleports += 1,
                        ClientboundGamePacket::StartConfiguration(_) => {
                            tap.game = false;
                            tap.registries = Registries::default();
                        }
                        ClientboundGamePacket::SystemChat(p) => tap.chat.push(p.content.to_string()),
                        ClientboundGamePacket::DisguisedChat(p) => tap.chat.push(format!("<{}> {}", p.chat_type.name, p.message)),
                        ClientboundGamePacket::Disconnect(p) => tap.disconnect = Some(p.reason.to_string()),
                        ClientboundGamePacket::PongResponse(p) => {
                            if let Some(sent) = tap.pings.remove(&p.time) {
                                tap.rtt_us.push((now - sent).as_micros() as u64);
                            }
                        }
                        _ => {}
                    }
                    (packet.name().to_owned(), None)
                }
                Err(e) => ("undecoded".to_owned(), Some(e)),
            }
        } else {
            match decode::<ClientboundConfigPacket>(Ctx::new(&tap.registries), &raw) {
                Ok(packet) => {
                    match &packet {
                        ClientboundConfigPacket::RegistryData(p) => tap.registries.contents.append(
                            p.registry_id.clone(),
                            p.entries.iter().cloned().map(|(id, tag)| (id, tag.map(Into::into))).collect(),
                        ),
                        ClientboundConfigPacket::UpdateTags(p) => tap.registries.tags.extend(&p.tags),
                        ClientboundConfigPacket::FinishConfiguration(_) => tap.game = true,
                        _ => {}
                    }
                    (format!("config/{}", packet.name()), None)
                }
                Err(e) => ("config/undecoded".to_owned(), Some(e)),
            }
        };
        let entry = tap.got.entry(name.clone()).or_default();
        *entry = (entry.0 + 1, entry.1 + raw.len());
        if tap.order.len() < 4000 {
            tap.order.push(name);
        }
        if let Some(e) = failed {
            *tap.failed.entry(e).or_default() += 1;
        }
        drop(tap);
        self.inbound.lock().unwrap().push_back(raw);
    }

    /// Asks the server for a pong, over the listener, the hub and the bot's connection.
    pub fn ping(&self, id: u64) {
        self.tap.lock().unwrap().pings.insert(id, Instant::now());
        let _ = self.out.send(encode::<ServerboundGamePacket>(Ctx::default(), ServerboundPingRequest { time: id }));
    }
}

impl Link for Direct {
    fn pump(&self, _: &mut World, _: Entity) -> Vec<Box<[u8]>> {
        self.inbound.lock().unwrap().drain(..).map(|raw| Box::from(&*raw)).collect()
    }

    fn bot_packet(&self, packet: &ServerboundGamePacket, raw: Raw) {
        if matches!(packet, ServerboundGamePacket::PlayerLoaded(_)) {
            self.tap.lock().unwrap().loaded_at = Some(Instant::now());
        }
        let _ = self.out.send(raw);
    }

    fn bot_config_packet(&self, raw: Raw) {
        let _ = self.out.send(raw);
    }

    fn may_act(&self) -> bool {
        true
    }
}

pub struct StandIn {
    pub client: Client,
    pub direct: Arc<Direct>,
    reader: tokio::task::JoinHandle<()>,
}

impl StandIn {
    /// Joins as a person would, under a name of their own.
    pub async fn join(name: &str) -> Self {
        let since = Instant::now();
        let joined = login(([127, 0, 0, 1], crate::listener::PORT).into(), name).await;
        let out = spawn_writer(joined.writer, Arc::new(Meter::default()));
        let direct = Arc::new(Direct {
            inbound: Mutex::default(),
            out,
            tap: Mutex::default(),
            since,
            closed: Mutex::new(false),
        });
        let mut raw_reader = joined.reader;
        let link = direct.clone();
        let reader = tokio::spawn(async move {
            while let Ok(raw) = raw_reader.read().await {
                link.receive(Raw::from(raw));
            }
            *link.closed.lock().unwrap() = true;
        });
        let client = bot::spawn("stand-in", joined.profile, direct.clone());
        Self { client, direct, reader }
    }

    /// Closes the game, without a word to the server: what a vanilla client does too.
    pub fn leave(self) {
        bot::stop(&self.client);
        self.reader.abort();
    }
}
