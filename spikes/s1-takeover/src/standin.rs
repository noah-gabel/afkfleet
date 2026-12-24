//! The stand-in for a person's client: a second azalea client that joins the listener over a
//! real socket. Every packet it's sent is also decoded here, one by one, and what doesn't
//! decode to its last byte is kept.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use azalea::Client;
use azalea::buf::Ctx;
use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::protocol::packets::ProtocolPacket;
use azalea::protocol::packets::config::{ClientboundConfigPacket, ServerboundConfigPacket, s_resource_pack};
use azalea::protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket, ServerboundPingRequest};
use azalea::registry::builtin::EntityKind;
use azalea::registry::holder::Registries;
use tokio::sync::mpsc;
use uuid::Uuid;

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
    /// The player list as a vanilla client keeps it.
    pub listed: BTreeSet<Uuid>,
    /// The players' entities it was sent, and those that had no entry in the list when they came.
    pub players: u32,
    pub strangers: Vec<Uuid>,
    /// The resource packs it was offered: in the game phase or before it, and whether required.
    pub packs: Vec<(bool, bool)>,
    pub pack_answered_at: Option<Instant>,
    pub configured_at: Option<Instant>,
    /// The server's acknowledgements of changed blocks: the numbers the client gave them.
    pub acks: Vec<u32>,
    /// The dimension of the last login or respawn.
    pub dimension: String,
}

/// What a stand-in does with a teleport of the server, once it's told to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Teleports {
    #[default]
    Answered,
    /// Nothing leaves the client any more from the teleport on: its connection is going.
    Silent,
    /// The teleport hasn't reached the client yet, which walks on from where it was.
    Unseen,
}

pub struct Direct {
    inbound: Mutex<VecDeque<Raw>>,
    out: mpsc::UnboundedSender<Raw>,
    pub tap: Mutex<Tap>,
    pub since: Instant,
    pub closed: Mutex<bool>,
    pub teleports: Mutex<Teleports>,
    silent: AtomicBool,
    /// A dead bot stays dead: the person looks at the death screen.
    pub stays_dead: AtomicBool,
}

impl Direct {
    fn send(&self, raw: Raw) {
        if !self.silent.load(Ordering::Relaxed) {
            let _ = self.out.send(raw);
        }
    }

    fn receive(&self, raw: Raw) {
        let mut unseen = false;
        let mut tap = self.tap.lock().unwrap();
        let now = Instant::now();
        let (name, failed) = if tap.game {
            match decode::<ClientboundGamePacket>(Ctx::new(&tap.registries), &raw) {
                Ok(packet) => {
                    match &packet {
                        ClientboundGamePacket::Login(p) => {
                            tap.login_at = Some(now);
                            tap.dimension = p.common.dimension.to_string();
                            tap.listed.clear();
                        }
                        ClientboundGamePacket::Respawn(p) => tap.dimension = p.common.dimension.to_string(),
                        ClientboundGamePacket::PlayerInfoUpdate(p) if p.actions.add_player => {
                            tap.listed.extend(p.entries.iter().map(|entry| entry.profile.uuid));
                        }
                        ClientboundGamePacket::PlayerInfoRemove(p) => {
                            tap.listed.retain(|id| !p.profile_ids.contains(id));
                        }
                        ClientboundGamePacket::AddEntity(p) if p.entity_type == EntityKind::Player => {
                            tap.players += 1;
                            if !tap.listed.contains(&p.uuid) {
                                tap.strangers.push(p.uuid);
                            }
                        }
                        ClientboundGamePacket::BlockChangedAck(p) => tap.acks.push(p.seq),
                        ClientboundGamePacket::ResourcePackPush(p) => tap.packs.push((true, p.required)),
                        ClientboundGamePacket::LevelChunkWithLight(_) => tap.chunks_at = Some(now),
                        ClientboundGamePacket::PlayerPosition(_) => {
                            tap.teleports += 1;
                            match *self.teleports.lock().unwrap() {
                                Teleports::Answered => {}
                                Teleports::Silent => self.silent.store(true, Ordering::Relaxed),
                                Teleports::Unseen => unseen = true,
                            }
                        }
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
                        ClientboundConfigPacket::ResourcePackPush(p) => tap.packs.push((false, p.required)),
                        ClientboundConfigPacket::FinishConfiguration(_) => {
                            tap.game = true;
                            tap.configured_at = Some(now);
                        }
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
        if !unseen {
            self.inbound.lock().unwrap().push_back(raw);
        }
    }

    /// Bytes no version of azalea can read as a packet: a ping with one byte too many.
    pub fn send_unreadable(&self) {
        let mut raw = encode::<ServerboundGamePacket>(Ctx::default(), ServerboundPingRequest { time: 1 }).to_vec();
        raw.push(0);
        self.send(Raw::from(raw));
    }

    /// Asks the server for a pong, over the listener, the hub and the bot's connection.
    pub fn ping(&self, id: u64) {
        self.tap.lock().unwrap().pings.insert(id, Instant::now());
        self.send(encode::<ServerboundGamePacket>(Ctx::default(), ServerboundPingRequest { time: id }));
    }
}

/// A client's answer to a resource pack, with another word on it: the packet's last number.
fn with_word(raw: &Raw, word: u8) -> Raw {
    let mut bytes = raw.to_vec();
    *bytes.last_mut().unwrap() = word;
    Raw::from(bytes)
}

impl Link for Direct {
    fn pump(&self, _: &mut World, _: Entity) -> Vec<Box<[u8]>> {
        self.inbound.lock().unwrap().drain(..).map(|raw| Box::from(&*raw)).collect()
    }

    fn bot_packet(&self, packet: &ServerboundGamePacket, raw: Raw) {
        if matches!(packet, ServerboundGamePacket::PlayerLoaded(_)) {
            self.tap.lock().unwrap().loaded_at = Some(Instant::now());
        }
        if matches!(packet, ServerboundGamePacket::ClientCommand(_)) && self.stays_dead.load(Ordering::Relaxed) {
            return;
        }
        self.send(raw);
    }

    fn bot_config_packet(&self, raw: Raw) {
        // A person takes a moment to answer a server's resource pack, and a vanilla client says
        // "downloaded" on the way, which azalea has no name for.
        if let Ok(ServerboundConfigPacket::ResourcePack(p)) = decode::<ServerboundConfigPacket>(Ctx::default(), &raw) {
            if p.action == s_resource_pack::Action::Accepted {
                self.send(raw.clone());
                return self.send(with_word(&raw, 4));
            }
            std::thread::sleep(std::time::Duration::from_millis(800));
            self.tap.lock().unwrap().pack_answered_at = Some(Instant::now());
        }
        self.send(raw);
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
            teleports: Mutex::default(),
            silent: AtomicBool::new(false),
            stays_dead: AtomicBool::new(false),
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
