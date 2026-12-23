//! The bot's process between the server, azalea and the client that takes the bot over.
//!
//! - Every packet of the server is a raw packet here first: it goes into the cache, to azalea
//!   (which has no socket of its own) and, while a client holds the bot, to that client.
//! - Everything azalea sends comes through [`Hub::bot_packet`], and [`Gate`] decides whether it
//!   goes out. That is what keeps azalea silent while a person plays.
//! - Each packet that must be answered (a ping, a teleport, a chunk batch) has exactly one
//!   answerer, whatever the moment the bot changes hands. [`Gate::Attaching`] and
//!   [`Gate::Detaching`] are there for that: azalea first deals with everything that came
//!   before the change, and nothing after it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Mutex;
use std::time::Instant;

use azalea::auth::game_profile::GameProfile;
use azalea::buf::Ctx;
use azalea::core::direction::Direction;
use azalea::core::position::{BlockPos, Vec3};
use azalea::ecs::entity::Entity;
use azalea::ecs::world::World;
use azalea::entity::LookDirection;
use azalea::inventory::operations::ClickType;
use azalea::protocol::packets::ProtocolPacket;
use azalea::protocol::packets::config::ClientboundConfigPacket;
use azalea::protocol::packets::game::s_container_click::{HashedStack, ServerboundContainerClick};
use azalea::protocol::packets::game::{
    ClientboundDisconnect, ClientboundDisguisedChat, ClientboundGamePacket, ClientboundKeepAlive, ClientboundPlayerInfoRemove,
    ClientboundPlayerPosition, ServerboundAcceptTeleportation,
    ServerboundChunkBatchReceived, ServerboundClientCommand, ServerboundContainerClose, ServerboundGamePacket, ServerboundPlayerAction,
    ServerboundPlayerCommand, ServerboundPlayerInput, ServerboundPong, ServerboundResourcePack, s_player_action,
    s_client_command, s_player_command, s_resource_pack,
};
use azalea::protocol::write::serialize_packet;
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use crate::bot::{self, Link};
use crate::cache::{Cache, Here, offered};
use crate::way_a;
use crate::wire::{Raw, decode, encode, packet_id, wire_len};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The join and the world rebuilt from what azalea holds.
    A,
    /// The server's raw packets, cached and replayed.
    B,
}

/// Who may speak to the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// azalea holds the bot.
    Free,
    /// A client waits. azalea answers what came up to packet `split`, and does nothing else.
    Attaching { split: u64 },
    /// The client holds the bot.
    Held,
    /// The client is gone. azalea still catches up with what came up to `split`.
    Detaching { split: u64 },
}

/// What the client last told the server about the bot, for azalea's own state.
#[derive(Clone, Debug)]
pub struct Mirror {
    pub position: Vec3,
    pub look: LookDirection,
    pub on_ground: bool,
    pub slot: u8,
}

pub struct ClientLeg {
    tx: mpsc::UnboundedSender<Raw>,
    pub playing: bool,
    pub loaded: bool,
    skip_delimiter: bool,
    /// Our own teleport to where the bot stands; its answer never reaches the server.
    spawn_teleport: Option<u32>,
    pings: VecDeque<u32>,
    /// The server's teleports the client hasn't answered, with the place each of them means.
    teleports: VecDeque<(u32, Vec3, LookDirection)>,
    batches: u32,
    /// The players whose entry in the list goes once the client's world is there.
    delist: Vec<Uuid>,
    input: ServerboundPlayerInput,
    sprinting: bool,
    mining: Option<BlockPos>,
    keep_alive: Option<(u64, Instant)>,
    pub since: Instant,
    pub ready_at: Option<Instant>,
}

/// One takeover's numbers.
#[derive(Clone, Debug, Default)]
pub struct JoinStats {
    pub packets: usize,
    pub raw_bytes: usize,
    pub wire_bytes: usize,
    pub by_name: BTreeMap<&'static str, (usize, usize)>,
    pub build_us: u128,
    /// Changed blocks in the join, light that comes in packets of its own, and the chunks and
    /// light packets that come after the first changed block.
    pub changed_blocks: u32,
    pub light_updates: u32,
    pub light_after_blocks: u32,
}

#[derive(Default, Clone, Debug)]
pub struct Tally {
    /// What the server did to the bot's own body: pushes and hits.
    pub pushed: Vec<String>,
    /// What a world rebuilt from azalea's state lacks, at the last takeover.
    pub gap: Vec<String>,
    /// The server's teleports, with who had the bot and where it was.
    pub teleports: Vec<String>,
    /// How many teleports came in each state of the gate.
    pub teleports_met: BTreeMap<&'static str, u32>,
    /// How many of them the client left open, so that the hub answered them at the hand-back.
    pub teleports_left_open: u32,
    /// The raw and the compressed bytes of the last configuration phase a client was sent.
    pub configuration: (usize, usize),
    /// Which packets the last join had written by azalea's encoder, not from the server's bytes.
    pub written: BTreeSet<&'static str>,
    /// How a configuration rebuilt from azalea's state differs from the server's.
    pub rebuilt: Vec<String>,
    /// Everything the server sent in the game phase.
    pub server_sent: BTreeMap<&'static str, u32>,
    /// Every kind of packet the server sent: how many azalea writes back byte for byte, how
    /// many it writes otherwise.
    pub fidelity: BTreeMap<String, (u32, u32)>,
    pub undecoded: BTreeMap<String, u32>,
    pub panicked: BTreeMap<&'static str, u32>,
    pub bot_sent: BTreeMap<&'static str, u32>,
    pub bot_held_back: BTreeMap<&'static str, u32>,
    pub client_sent: BTreeMap<&'static str, u32>,
    pub client_swallowed: BTreeMap<&'static str, u32>,
    pub client_undecoded: BTreeMap<String, u32>,
}

pub struct Inner {
    /// The last position the server was told, and whether the client told it.
    told: Option<(bool, Vec3)>,
    /// How far the bot's body jumped at each change of hands, in blocks: client to bot, or back.
    pub seams: Vec<(bool, f64)>,
    started: Instant,
    pub way: Way,
    to_server: mpsc::UnboundedSender<Raw>,
    pub profile: GameProfile,
    pub session_id: Uuid,
    game: bool,
    pub cache: Cache,
    /// The number of a client's packet that answers a resource pack.
    pack_answer: u32,
    /// The bot lies dead and waits for somebody to ask for its respawn.
    dead: bool,
    seq: u64,
    queue: VecDeque<(u64, Raw)>,
    backlog: Vec<Raw>,
    pub gate: Gate,
    settled: u8,
    config_wanted: Option<oneshot::Sender<Vec<Raw>>>,
    waiting: Option<ClientLeg>,
    pub client: Option<ClientLeg>,
    pub mirror: Option<Mirror>,
    pub here: Here,
    bot_input: ServerboundPlayerInput,
    bot_sprinting: bool,
    own_id: Option<azalea::core::entity_id::MinecraftEntityId>,
    chat: Vec<String>,
    window_due: bool,
    /// What came while a client waited is only now looked at.
    late: bool,
    pub join: JoinStats,
    pub tally: Tally,
    pub check_fidelity: bool,
    pub keep_alive_rtt: Vec<f64>,
    pub decode_ns: (u64, u128),
    pub keep_ns: (u64, u128),
    pings: BTreeMap<u64, Instant>,
    pub direct_rtt_us: Vec<u64>,
}

pub struct Hub(Mutex<Inner>);

/// Where a teleport puts a bot that is at `from`: each of its numbers is a place, or a step.
fn landing(p: &ClientboundPlayerPosition, from: (Vec3, LookDirection)) -> (Vec3, LookDirection) {
    let step = |relative: bool, from: f64, number: f64| if relative { from + number } else { number };
    let (at, look, to, relative) = (from.0, from.1, &p.change, &p.relative);
    let turn = |relative, from: f32, number: f32| step(relative, from.into(), number.into()) as f32;
    (
        Vec3::new(
            step(relative.x, at.x, to.pos.x),
            step(relative.y, at.y, to.pos.y),
            step(relative.z, at.z, to.pos.z),
        ),
        LookDirection::new(
            turn(relative.y_rot, look.y_rot(), to.look_direction.y_rot()),
            turn(relative.x_rot, look.x_rot(), to.look_direction.x_rot()),
        ),
    )
}

fn count<K: Ord>(map: &mut BTreeMap<K, u32>, key: K) {
    *map.entry(key).or_default() += 1;
}

impl Hub {
    pub fn new(way: Way, to_server: mpsc::UnboundedSender<Raw>, profile: GameProfile, session_id: Uuid) -> Self {
        Self(Mutex::new(Inner {
            way,
            to_server,
            profile,
            session_id,
            game: false,
            cache: Cache::default(),
            pack_answer: packet_id(&encode::<ServerboundGamePacket>(Ctx::default(), ServerboundResourcePack {
                id: Uuid::nil(),
                action: s_resource_pack::Action::Accepted,
            })),
            dead: false,
            seq: 0,
            queue: VecDeque::new(),
            backlog: Vec::new(),
            gate: Gate::Free,
            settled: 0,
            config_wanted: None,
            waiting: None,
            client: None,
            mirror: None,
            here: Here {
                position: Vec3::ZERO,
                look: LookDirection::default(),
                on_ground: false,
                slot: 0,
                teleport_id: 0,
            },
            bot_input: ServerboundPlayerInput::default(),
            bot_sprinting: false,
            own_id: None,
            started: Instant::now(),
            told: None,
            seams: Vec::new(),
            chat: Vec::new(),
            window_due: false,
            late: false,
            join: JoinStats::default(),
            tally: Tally::default(),
            check_fidelity: true,
            keep_alive_rtt: Vec::new(),
            decode_ns: (0, 0),
            keep_ns: (0, 0),
            pings: BTreeMap::new(),
            direct_rtt_us: Vec::new(),
        }))
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        f(&mut self.0.lock().unwrap())
    }

    pub fn held(&self) -> bool {
        self.with(|h| h.gate != Gate::Free)
    }

    /// A packet of the server.
    pub fn server_packet(&self, raw: Raw) {
        self.with(|h| {
            h.seq += 1;
            let seq = h.seq;
            h.queue.push_back((seq, raw.clone()));
            if matches!(h.gate, Gate::Attaching { .. }) {
                h.backlog.push(raw);
            } else {
                h.process(raw);
            }
        });
    }

    /// The configuration phase for a client that has just logged in, from the ECS thread.
    pub async fn configuration(&self) -> Vec<Raw> {
        let (tx, rx) = oneshot::channel();
        self.with(|h| h.config_wanted = Some(tx));
        rx.await.unwrap()
    }

    /// The client has finished its configuration phase: it's given the bot at the next moment
    /// that is one for the server, azalea and the cache alike.
    pub fn client_ready(&self, tx: mpsc::UnboundedSender<Raw>, since: Instant) {
        self.with(|h| {
            h.waiting = Some(ClientLeg {
                tx,
                playing: false,
                loaded: false,
                skip_delimiter: false,
                spawn_teleport: None,
                pings: VecDeque::new(),
                teleports: VecDeque::new(),
                batches: 0,
                delist: Vec::new(),
                input: ServerboundPlayerInput::default(),
                sprinting: false,
                mining: None,
                keep_alive: None,
                since,
                ready_at: None,
            });
        });
    }

    /// Asks the server for a pong on the bot's own connection, to compare with the client's.
    pub fn ping_server(&self, id: u64) {
        self.with(|h| {
            h.pings.insert(id, Instant::now());
            h.send(ServerboundGamePacket::PingRequest(
                azalea::protocol::packets::game::ServerboundPingRequest { time: id },
            ));
        });
    }

    /// Our own keep-alive to the client, so that a dead one is noticed. The server's never
    /// reach it.
    pub fn keep_client_alive(&self) {
        self.with(|h| {
            if let Some(client) = &mut h.client {
                let id = client.since.elapsed().as_millis() as u64;
                client.keep_alive = Some((id, Instant::now()));
                let _ = client.tx.send(encode::<ClientboundGamePacket>(
                    Ctx::default(),
                    ClientboundKeepAlive { id },
                ));
            }
        });
    }

    /// Sends the client back into the configuration phase, as a server's own
    /// `start_configuration` would. It's how the client's leg of that is tried without a
    /// server that does it.
    pub fn reconfigure_client(&self) {
        self.with(|h| {
            if let Some(client) = &h.client {
                let _ = client.tx.send(encode::<ClientboundGamePacket>(
                    Ctx::default(),
                    azalea::protocol::packets::game::ClientboundStartConfiguration,
                ));
            }
            h.let_go();
        });
    }

    /// The client is gone, by its own doing or ours.
    pub fn client_gone(&self) {
        self.with(|h| {
            h.waiting = None;
            h.let_go();
        });
    }

    /// A packet of the client in the game phase. Answers whether the client may go on.
    pub fn client_packet(&self, raw: Raw) -> bool {
        self.with(|h| h.client_packet(raw))
    }
}

impl Inner {
    fn send(&self, packet: ServerboundGamePacket) {
        let raw = serialize_packet(Ctx::new(&self.cache.registries), &packet).unwrap();
        let _ = self.to_server.send(Raw::from(raw));
    }

    fn check(&mut self, name: &str, raw: &Raw, written: Option<Box<[u8]>>) {
        let entry = self.tally.fidelity.entry(name.to_owned()).or_default();
        if written.is_some_and(|written| *written == **raw) {
            entry.0 += 1;
        } else {
            entry.1 += 1;
        }
    }

    fn process(&mut self, raw: Raw) {
        let started = Instant::now();
        if !self.game {
            match decode::<ClientboundConfigPacket>(Ctx::new(&self.cache.registries), &raw) {
                Ok(packet) => {
                    if self.check_fidelity {
                        let written = serialize_packet(Ctx::new(&self.cache.registries), &packet).ok();
                        self.check(&format!("config/{}", packet.name()), &raw, written);
                    }
                    self.cache.config_packet(&raw, &packet);
                    if matches!(packet, ClientboundConfigPacket::FinishConfiguration(_)) {
                        self.game = true;
                    }
                }
                Err(e) => count(&mut self.tally.undecoded, e),
            }
            return;
        }
        match decode::<ClientboundGamePacket>(Ctx::new(&self.cache.registries), &raw) {
            Ok(packet) => {
                count(&mut self.tally.server_sent, packet.name());
                if let ClientboundGamePacket::PongResponse(p) = &packet
                    && let Some(sent) = self.pings.remove(&p.time)
                {
                    self.direct_rtt_us.push(sent.elapsed().as_micros() as u64);
                }
                self.decode_ns.0 += 1;
                self.decode_ns.1 += started.elapsed().as_nanos();
                if self.check_fidelity {
                    // azalea panics on writing some of what it reads.
                    let registries = &self.cache.registries;
                    let written = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        serialize_packet(Ctx::new(registries), &packet).ok()
                    }));
                    if written.is_err() {
                        count(&mut self.tally.panicked, packet.name());
                    }
                    self.check(packet.name(), &raw, written.ok().flatten());
                }
                match &packet {
                    ClientboundGamePacket::StartConfiguration(_) => {
                        self.game = false;
                        self.cache.reset();
                    }
                    ClientboundGamePacket::Login(p) => {
                        self.own_id = Some(p.entity_id);
                        self.dead = false;
                    }
                    ClientboundGamePacket::Respawn(_) => self.dead = false,
                    ClientboundGamePacket::SetHealth(p) => self.dead = p.health <= 0.,
                    ClientboundGamePacket::PlayerPosition(p) => {
                        let at = self.mirror.as_ref().map_or(self.here.position, |m| m.position);
                        count(&mut self.tally.teleports_met, match self.gate {
                            _ if self.late => "a client was about to get the bot",
                            Gate::Free => "azalea had the bot",
                            Gate::Attaching { .. } => unreachable!("kept in the backlog"),
                            Gate::Held => "a client had the bot",
                            Gate::Detaching { .. } => "azalea was about to get it back",
                        });
                        self.tally.teleports.push(format!("{:?} at {at:?} to {:?} {:?}", self.gate, p.change.pos, p.relative));
                    }
                    ClientboundGamePacket::SetEntityMotion(p) if Some(p.id) == self.own_id => {
                        self.tally.pushed.push(format!("{:?} {:?} {p:?}", self.started.elapsed(), self.gate));
                    }
                    ClientboundGamePacket::DamageEvent(p) if Some(p.entity_id) == self.own_id => {
                        self.tally.pushed.push(format!("{:?} {:?} {p:?}", self.started.elapsed(), self.gate));
                    }
                    ClientboundGamePacket::SetHeldSlot(p) => self.here.slot = p.slot as u8,
                    _ => {}
                }
                let started = Instant::now();
                self.cache.game_packet(&raw, &packet);
                self.keep_ns.0 += 1;
                self.keep_ns.1 += started.elapsed().as_nanos();
                self.forward(raw, &packet);
            }
            Err(e) => {
                count(&mut self.tally.undecoded, e);
                if let Some(client) = &self.client {
                    let _ = client.tx.send(raw);
                }
            }
        }
    }

    /// What the server is told of the bot's place, by the client or by azalea.
    fn tell(&mut self, client: bool, packet: &ServerboundGamePacket) {
        use ServerboundGamePacket as P;
        let at = match packet {
            P::MovePlayerPos(p) => p.pos,
            P::MovePlayerPosRot(p) => p.pos,
            // The server's own doing: not a jump of ours.
            P::AcceptTeleportation(p) => {
                self.told = Some((client, p.position));
                return;
            }
            _ => return,
        };
        if let Some((by, last)) = self.told
            && by != client
        {
            self.seams.push((client, last.distance_to(at)));
        }
        self.told = Some((client, at));
    }

    /// A server's packet on its way to the client that holds the bot.
    fn forward(&mut self, raw: Raw, packet: &ClientboundGamePacket) {
        use ClientboundGamePacket as P;
        let registries = &self.cache.registries;
        let Some(client) = &mut self.client else { return };
        let raw = match packet {
            // The bot's process answers these for as long as the session lives.
            P::KeepAlive(_) | P::CookieRequest(_) | P::StoreCookie(_) => return,
            // It would send the person's client, with their own account, to another server.
            P::Transfer(_) => return,
            // A client that joined in the middle has none of the state signed chat needs: the
            // running index a vanilla client counts from 0, the cache of signatures, the
            // senders' chain. So it's shown the same line as chat without a signature.
            P::PlayerChat(p) => encode::<ClientboundGamePacket>(
                Ctx::new(registries),
                ClientboundDisguisedChat { message: p.content(), chat_type: p.chat_type.clone() },
            ),
            P::DeleteChat(_) => return,
            P::Login(_) => {
                // `enforces_secure_chat` is the packet's last byte.
                let mut bytes = raw.to_vec();
                *bytes.last_mut().unwrap() = 0;
                Raw::from(bytes)
            }
            P::ResourcePackPush(_) => offered(&raw),
            P::BundleDelimiter(_) if client.skip_delimiter => {
                client.skip_delimiter = false;
                return;
            }
            P::Ping(p) => {
                client.pings.push_back(p.id);
                raw
            }
            P::PlayerPosition(p) => {
                // From this packet on the server takes no move of the client's until it's
                // answered. So a relative one counts from where the bot is now, not from where a
                // client that hasn't seen it yet walks on to.
                let from = client.teleports.back().map(|(_, at, look)| (*at, *look))
                    .or_else(|| self.mirror.as_ref().map(|m| (m.position, m.look)))
                    .unwrap();
                let (at, look) = landing(p, from);
                client.teleports.push_back((p.id, at, look));
                raw
            }
            P::ChunkBatchFinished(_) => {
                client.batches += 1;
                raw
            }
            _ => raw,
        };
        let _ = client.tx.send(raw);
        if matches!(packet, P::StartConfiguration(_)) {
            // azalea answers the server's leg of it. The client goes through a phase of its own,
            // from the new cache, once the server's is over.
            self.client = None;
            self.mirror = None;
            self.settled = 0;
            self.gate = Gate::Detaching { split: self.seq };
        }
    }

    fn client_packet(&mut self, raw: Raw) -> bool {
        use ServerboundGamePacket as P;
        // The bot has answered its packs already, and azalea can't read each of a client's words
        // on one (`listener::ACCEPTED`).
        if packet_id(&raw) == self.pack_answer {
            count(&mut self.tally.client_swallowed, "resource_pack");
            return true;
        }
        let packet = match decode::<P>(Ctx::new(&self.cache.registries), &raw) {
            Ok(packet) => packet,
            Err(e) => {
                // Nobody knows what it would do, so the server never sees it: the bot is taken back.
                println!("hub: the client's packet {} can't be read, so its game ends: {e}", packet_id(&raw));
                let reason = format!("The bot can't read a packet of this game (number {}), so it plays on alone.", packet_id(&raw));
                if let Some(client) = self.client.as_ref().or(self.waiting.as_ref()) {
                    let reason = azalea::FormattedText::from(reason);
                    let _ = client.tx.send(encode::<ClientboundGamePacket>(Ctx::default(), ClientboundDisconnect { reason }));
                }
                count(&mut self.tally.client_undecoded, e);
                self.waiting = None;
                self.let_go();
                return false;
            }
        };
        let name = packet.name();
        let (Some(client), Some(mirror)) = (&mut self.client, &mut self.mirror) else {
            return true;
        };
        let mut pass = true;
        match &packet {
            P::KeepAlive(p) => {
                if let Some((id, sent)) = client.keep_alive.take()
                    && id == p.id
                {
                    self.keep_alive_rtt.push(sent.elapsed().as_secs_f64() * 1000.);
                }
                pass = false;
            }
            P::AcceptTeleportation(p) => {
                if client.spawn_teleport == Some(p.id) {
                    client.spawn_teleport = None;
                    pass = false;
                } else {
                    client.teleports.retain(|(id, _, _)| *id != p.id);
                    mirror.position = p.position;
                    mirror.look = p.direction;
                }
            }
            P::Pong(p) => client.pings.retain(|id| *id != p.id),
            P::ChunkBatchReceived(_) => {
                pass = client.batches > 0;
                client.batches = client.batches.saturating_sub(1);
            }
            // Signed, or counted, with the bot's key and the bot's session: azalea's part.
            P::Chat(p) => {
                self.chat.push(p.message.clone());
                pass = false;
            }
            P::ChatCommand(p) => {
                self.chat.push(format!("/{}", p.command));
                pass = false;
            }
            P::ChatCommandSigned(p) => {
                self.chat.push(format!("/{}", p.command));
                pass = false;
            }
            P::ChatAck(_) | P::ChatSessionUpdate(_) => pass = false,
            // The bot's view distance stays the session's; the client's brand and channels are
            // its own.
            P::ClientInformation(_) | P::CustomPayload(_) => pass = false,
            // The bot has answered both already.
            P::ResourcePack(_) | P::CookieResponse(_) | P::ConfigurationAcknowledged(_) => pass = false,
            // Until it has taken the teleport to where the bot stands, a client's moves are
            // from nowhere.
            P::MovePlayerPos(_) | P::MovePlayerPosRot(_) | P::MovePlayerRot(_) | P::MovePlayerStatusOnly(_)
                if client.spawn_teleport.is_some() =>
            {
                pass = false;
            }
            P::MovePlayerPos(p) => {
                mirror.position = p.pos;
                mirror.on_ground = p.flags.on_ground;
            }
            P::MovePlayerPosRot(p) => {
                mirror.position = p.pos;
                mirror.look = p.look_direction;
                mirror.on_ground = p.flags.on_ground;
            }
            P::MovePlayerRot(p) => {
                mirror.look = p.look_direction;
                mirror.on_ground = p.flags.on_ground;
            }
            P::MovePlayerStatusOnly(p) => mirror.on_ground = p.flags.on_ground,
            P::PlayerInput(p) => client.input = p.clone(),
            P::PlayerCommand(p) => match p.action {
                s_player_command::Action::StartSprinting => client.sprinting = true,
                s_player_command::Action::StopSprinting => client.sprinting = false,
                _ => {}
            },
            P::PlayerAction(p) => match p.action {
                s_player_action::Action::StartDestroyBlock => client.mining = Some(p.pos),
                s_player_action::Action::AbortDestroyBlock | s_player_action::Action::StopDestroyBlock => {
                    client.mining = None;
                }
                _ => {}
            },
            P::SetCarriedItem(p) => mirror.slot = p.slot as u8,
            P::ContainerClose(_) => self.cache.window = None,
            _ => {}
        }
        if matches!(packet, P::PlayerLoaded(_)) && !client.loaded {
            client.loaded = true;
            client.ready_at = Some(Instant::now());
            // The open window comes now that the client has a world to show it over.
            self.window_due = true;
        }
        if pass {
            count(&mut self.tally.client_sent, name);
            self.tell(true, &packet);
            let _ = self.to_server.send(raw);
        } else {
            count(&mut self.tally.client_swallowed, name);
        }
        true
    }

    /// Has the server send the open window, or the inventory, whole: a click on no slot (-1),
    /// which does nothing, with a state ID the server doesn't have. A client's clicks, and the
    /// bot's, are never echoed when the server agrees with them, so nobody else is sure.
    fn resync(&self) {
        let (container_id, state_id) = match &self.cache.window {
            Some((id, _, window)) => (*id, window.state_id),
            None => (0, self.cache.inventory.state_id),
        };
        self.send(ServerboundGamePacket::ContainerClick(ServerboundContainerClick {
            container_id,
            state_id: (state_id + 16_000) & 32_767,
            slot_num: -1,
            button_num: 0,
            click_type: ClickType::Pickup,
            changed_slots: Default::default(),
            carried_item: HashedStack(None),
        }));
    }

    /// Takes the bot back from the client: answers what the client was asked and no longer
    /// answers, and lets go of everything it held.
    fn let_go(&mut self) {
        if matches!(self.gate, Gate::Attaching { .. }) {
            self.gate = Gate::Free;
            for raw in std::mem::take(&mut self.backlog) {
                self.process(raw);
            }
        }
        let Some(client) = self.client.take() else {
            self.respawn();
            return;
        };
        for id in &client.pings {
            self.send(ServerboundGamePacket::Pong(ServerboundPong { id: *id }));
        }
        self.tally.teleports_left_open += client.teleports.len() as u32;
        for (id, position, direction) in &client.teleports {
            let answer = ServerboundGamePacket::AcceptTeleportation(ServerboundAcceptTeleportation {
                id: *id,
                position: *position,
                direction: *direction,
            });
            self.tell(false, &answer);
            self.send(answer);
            if let Some(mirror) = &mut self.mirror {
                mirror.position = *position;
                mirror.look = *direction;
            }
        }
        for _ in 0..client.batches {
            self.send(ServerboundGamePacket::ChunkBatchReceived(ServerboundChunkBatchReceived {
                desired_chunks_per_tick: 9.,
            }));
        }
        if let Some(pos) = client.mining {
            self.send(ServerboundGamePacket::PlayerAction(ServerboundPlayerAction {
                action: s_player_action::Action::AbortDestroyBlock,
                pos,
                direction: Direction::Down,
                seq: 0,
            }));
        }
        self.send(ServerboundGamePacket::PlayerAction(ServerboundPlayerAction {
            action: s_player_action::Action::ReleaseUseItem,
            pos: BlockPos::new(0, 0, 0),
            direction: Direction::Down,
            seq: 0,
        }));
        if client.input != ServerboundPlayerInput::default() {
            self.send(ServerboundGamePacket::PlayerInput(ServerboundPlayerInput::default()));
        }
        if client.sprinting {
            self.stop_sprinting();
        }
        if let Some((container_id, _, _)) = self.cache.window.take() {
            self.send(ServerboundGamePacket::ContainerClose(ServerboundContainerClose { container_id }));
        }
        self.respawn();
        self.gate = Gate::Detaching { split: self.seq };
        self.settled = 0;
        self.resync();
    }

    /// Asks for the respawn of a bot that is dead when it changes hands: azalea asked once, at
    /// the death, and was held back. The server ignores the question for a bot that lives.
    fn respawn(&self) {
        if self.dead {
            self.send(ServerboundGamePacket::ClientCommand(ServerboundClientCommand {
                action: s_client_command::Action::PerformRespawn,
            }));
        }
    }

    fn stop_sprinting(&self) {
        self.send(ServerboundGamePacket::PlayerCommand(ServerboundPlayerCommand {
            id: self.own_id.unwrap(),
            action: s_player_command::Action::StopSprinting,
            data: 0,
        }));
    }

    /// The bot stands still for the moment it changes hands.
    fn hold_still(&mut self) {
        if self.bot_input != ServerboundPlayerInput::default() {
            self.bot_input = ServerboundPlayerInput::default();
            self.send(ServerboundGamePacket::PlayerInput(ServerboundPlayerInput::default()));
        }
        if self.bot_sprinting {
            self.bot_sprinting = false;
            self.stop_sprinting();
        }
    }

    /// Gives the waiting client the bot. azalea has dealt with everything up to the split and
    /// the cache holds exactly that, so what is sent here is one moment of the session.
    fn attach(&mut self, world: &mut World, entity: Entity) {
        let Some(mut client) = self.waiting.take() else {
            self.gate = Gate::Free;
            for raw in std::mem::take(&mut self.backlog) {
                self.process(raw);
            }
            self.respawn();
            return;
        };
        let started = Instant::now();
        self.here.teleport_id = 1_000_000 + self.seq as u32;
        let packets = match self.way {
            Way::A => way_a::replay(world, entity, &self.here),
            Way::B => {
                let replay = self.cache.replay(&self.here);
                self.tally.written = replay.written;
                client.delist = replay.delist;
                replay.packets
            }
        };
        let mut stats = JoinStats { build_us: started.elapsed().as_micros(), ..JoinStats::default() };
        for raw in &packets {
            stats.packets += 1;
            stats.raw_bytes += raw.len();
            let wire = wire_len(raw, Some(256));
            stats.wire_bytes += wire;
            let packet = decode::<ClientboundGamePacket>(Ctx::new(&self.cache.registries), raw);
            match &packet {
                Ok(ClientboundGamePacket::SectionBlocksUpdate(p)) => stats.changed_blocks += p.states.len() as u32,
                Ok(ClientboundGamePacket::LightUpdate(_) | ClientboundGamePacket::LevelChunkWithLight(_)) => {
                    stats.light_updates += u32::from(matches!(packet, Ok(ClientboundGamePacket::LightUpdate(_))));
                    stats.light_after_blocks += u32::from(stats.changed_blocks > 0);
                }
                _ => {}
            }
            let name = packet.map_or("?", |p| p.name());
            let entry = stats.by_name.entry(name).or_default();
            *entry = (entry.0 + 1, entry.1 + wire);
        }
        self.join = stats;
        if self.check_fidelity {
            let rebuilt = if self.way == Way::A { packets.clone() } else { way_a::replay(world, entity, &self.here) };
            self.tally.gap = way_a::gap(&self.cache.registries, &rebuilt, &self.cache);
        }
        for raw in packets {
            let _ = client.tx.send(raw);
        }
        client.spawn_teleport = Some(self.here.teleport_id);
        client.playing = true;
        client.skip_delimiter = self.cache.in_bundle;
        self.mirror = Some(Mirror {
            position: self.here.position,
            look: self.here.look,
            on_ground: self.here.on_ground,
            slot: self.here.slot,
        });
        self.client = Some(client);
        self.gate = Gate::Held;
        self.late = true;
        for raw in std::mem::take(&mut self.backlog) {
            self.process(raw);
        }
        self.late = false;
    }
}

impl Link for Hub {
    fn pump(&self, world: &mut World, entity: Entity) -> Vec<Box<[u8]>> {
        let mut inject = Vec::new();
        let mut adopt = None;
        let mut mirror = None;
        let mut chat = Vec::new();
        self.with(|h| {
            if let Some(wanted) = h.config_wanted.take_if(|_| h.game && h.cache.login.is_some()) {
                let rebuilt = way_a::configuration(world, entity);
                h.tally.rebuilt = way_a::compare(&h.cache.config, &rebuilt);
                let packets = match h.way {
                    Way::A => rebuilt,
                    Way::B => h.cache.config.iter().map(|(_, raw)| raw.clone()).collect(),
                };
                h.tally.configuration = packets.iter()
                    .fold((0, 0), |sum, raw| (sum.0 + raw.len(), sum.1 + wire_len(raw, Some(256))));
                let _ = wanted.send(packets);
            }
            if h.gate == Gate::Free && h.waiting.is_some() && h.game && h.cache.login.is_some() {
                h.gate = Gate::Attaching { split: h.seq };
                h.settled = 0;
                h.hold_still();
            }
            let limit = match h.gate {
                Gate::Attaching { split } | Gate::Detaching { split } => split,
                Gate::Free | Gate::Held => u64::MAX,
            };
            while h.queue.front().is_some_and(|(seq, _)| *seq <= limit) {
                inject.push(Box::from(&*h.queue.pop_front().unwrap().1));
            }
            h.settled = if inject.is_empty() { h.settled + 1 } else { 0 };
            // Two frames without anything new: whatever azalea does because of a packet, in the
            // same frame or in the tick after it, is done.
            if h.settled >= 2 {
                h.settled = 0;
                match h.gate {
                    Gate::Attaching { .. } => h.attach(world, entity),
                    Gate::Detaching { .. } => {
                        h.gate = Gate::Free;
                        adopt = h.mirror.take();
                        if let Some(m) = &adopt {
                            h.here.position = m.position;
                            h.here.look = m.look;
                            h.here.on_ground = m.on_ground;
                            h.here.slot = m.slot;
                        }
                    }
                    Gate::Free | Gate::Held => {}
                }
            }
            if std::mem::take(&mut h.window_due) && h.client.is_some() {
                let packets = match h.way {
                    Way::A => way_a::window(world, entity),
                    Way::B => h.cache.replay_window(),
                };
                let client = h.client.as_mut().unwrap();
                for raw in packets {
                    let _ = client.tx.send(raw);
                }
                let mut profile_ids = std::mem::take(&mut client.delist);
                profile_ids.retain(|id| !h.cache.listed.contains_key(id));
                if !profile_ids.is_empty() {
                    let _ = client.tx.send(encode::<ClientboundGamePacket>(Ctx::default(), ClientboundPlayerInfoRemove { profile_ids }));
                }
                // And the server's own word on what is in it, or in the inventory.
                h.resync();
            }
            if matches!(h.gate, Gate::Held | Gate::Detaching { .. }) {
                mirror = h.mirror.clone();
            }
            chat = std::mem::take(&mut h.chat);
        });
        // Outside the lock: azalea's observers come back to `bot_packet`.
        if let Some(mirror) = mirror.or_else(|| adopt.clone()) {
            bot::follow(world, entity, &mirror);
        }
        if adopt.is_some() {
            bot::adopt(world, entity);
        }
        for content in chat {
            world.write_message(azalea::client_chat::SendChatEvent { entity, content });
        }
        inject
    }

    fn bot_packet(&self, packet: &ServerboundGamePacket, raw: Raw) {
        use ServerboundGamePacket as P;
        self.with(|h| {
            // What only the bot's own session can say, whoever plays.
            let session = matches!(
                packet,
                P::KeepAlive(_) | P::Chat(_) | P::ChatCommand(_) | P::ChatCommandSigned(_) | P::ChatAck(_)
                    | P::ChatSessionUpdate(_) | P::ResourcePack(_) | P::CookieResponse(_)
                    | P::ConfigurationAcknowledged(_)
            );
            let answer = matches!(packet, P::AcceptTeleportation(_) | P::Pong(_) | P::ChunkBatchReceived(_));
            let pass = match h.gate {
                Gate::Free => true,
                Gate::Attaching { .. } => session || answer,
                Gate::Held | Gate::Detaching { .. } => session,
            };
            if !pass {
                count(&mut h.tally.bot_held_back, packet.name());
                return;
            }
            count(&mut h.tally.bot_sent, packet.name());
            h.tell(false, packet);
            match packet {
                P::AcceptTeleportation(p) => {
                    h.here.position = p.position;
                    h.here.look = p.direction;
                }
                P::MovePlayerPos(p) => {
                    h.here.position = p.pos;
                    h.here.on_ground = p.flags.on_ground;
                }
                P::MovePlayerPosRot(p) => {
                    h.here.position = p.pos;
                    h.here.look = p.look_direction;
                    h.here.on_ground = p.flags.on_ground;
                }
                P::MovePlayerRot(p) => {
                    h.here.look = p.look_direction;
                    h.here.on_ground = p.flags.on_ground;
                }
                P::MovePlayerStatusOnly(p) => h.here.on_ground = p.flags.on_ground,
                P::SetCarriedItem(p) => h.here.slot = p.slot as u8,
                P::PlayerInput(p) => h.bot_input = p.clone(),
                P::PlayerCommand(p) => match p.action {
                    s_player_command::Action::StartSprinting => h.bot_sprinting = true,
                    s_player_command::Action::StopSprinting => h.bot_sprinting = false,
                    _ => {}
                },
                P::ContainerClose(_) => h.cache.window = None,
                _ => {}
            }
            let _ = h.to_server.send(raw);
        });
    }

    fn bot_config_packet(&self, raw: Raw) {
        self.with(|h| {
            let _ = h.to_server.send(raw);
        });
    }

    fn may_act(&self) -> bool {
        !self.held()
    }
}
