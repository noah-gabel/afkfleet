//! What the actions' scenario says when a step fails: the bot's side of the
//! wire and of its keys around the step, and what the server and the session say
//! of the bot (Plan.md P18.37).
//!
//! A step's check reads one RCON answer, and a wrong one doesn't say why: a
//! packet that never went out, one the server did nothing with, and a bot that's
//! gone answer the same. **It only looks:** a hook on the bot's App records, and
//! nothing here acts, waits for the bot or changes what a step checks.

use core::fmt::Write as _;
use core::time::Duration;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use azalea::ClientMovementState;
use azalea::app::{App, Update};
use azalea::core::entity_id::MinecraftEntityId;
use azalea::core::tick::GameTick;
use azalea::ecs::message::MessageReader;
use azalea::ecs::observer::On;
use azalea::ecs::query::{Has, With};
use azalea::ecs::schedule::IntoScheduleConfigs as _;
use azalea::ecs::system::Query;
use azalea::entity::{HasClientLoaded, Jumping, LocalEntity, Pose};
use azalea::movement::{LastSentInput, send_player_input_packet};
use azalea::packet::game::{ReceiveGamePacketEvent, SendGamePacketEvent};
use azalea::protocol::packets::game::{ClientboundGamePacket, ServerboundGamePacket};

/// How many of the last lines a failure shows: a step's own are the last ones,
/// since a line is only written when something other than time passes.
const SHOWN: usize = 120;

/// The bot's keys as azalea has them, after the tick that may have sent them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Keys {
    sneak: bool,
    jump: bool,
    /// The sneak flag of the last input azalea counts as sent.
    sent_sneak: Option<bool>,
    loaded: bool,
    pose: Option<Pose>,
}

/// What [`Keys`] are read from.
type Keyed = (
    &'static ClientMovementState,
    &'static Jumping,
    Option<&'static LastSentInput>,
    Has<HasClientLoaded>,
    Option<&'static Pose>,
);

/// What the hook saw.
#[derive(Debug)]
struct Record {
    began: Instant,
    /// How many game ticks the bot's App has run.
    ticks: u64,
    /// What happened, each with when and in which of the bot's ticks.
    lines: Vec<(Duration, u64, String)>,
    keys: Keys,
    /// The packets too many to name each: how many, and when the last one was.
    tick_ends: (u64, Duration),
    moves: (u64, Duration),
    heard: (u64, Duration),
}

impl Record {
    fn note(&mut self, line: String) {
        self.lines.push((self.began.elapsed(), self.ticks, line));
    }
}

/// The record of one bot's App, for a failed step's message.
#[derive(Debug, Clone)]
pub(crate) struct Witness(Arc<Mutex<Record>>);

impl Witness {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(Record {
            began: Instant::now(),
            ticks: 0,
            lines: Vec::new(),
            keys: Keys::default(),
            tick_ends: Default::default(),
            moves: Default::default(),
            heard: Default::default(),
        })))
    }

    fn lock(&self) -> MutexGuard<'_, Record> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes what the test does, between what the bot and the server do.
    pub(crate) fn note(&self, line: String) {
        self.lock().note(line);
    }

    /// The last lines, and the counts.
    pub(crate) fn told(&self) -> String {
        let record = self.lock();
        let now = record.began.elapsed();
        let mut told = format!(
            "the bot's App ran {} game ticks in {now:.3?}; {} tick ends sent, the last at {:.3?}; {} moves sent, the last at {:.3?}; {} packets heard, the last at {:.3?}; keys now: {:?}\n",
            record.ticks,
            record.tick_ends.0,
            record.tick_ends.1,
            record.moves.0,
            record.moves.1,
            record.heard.0,
            record.heard.1,
            record.keys,
        );
        let skipped = record.lines.len().saturating_sub(SHOWN);
        for (at, tick, line) in record.lines.iter().skip(skipped) {
            writeln!(told, "  {at:>10.3?} tick {tick:>5} {line}").unwrap();
        }
        told
    }

    /// Records what the bot of `app` sends and hears, and its keys. For an App
    /// hook.
    pub(crate) fn watch(&self, app: &mut App) {
        let sending = self.clone();
        app.add_observer(move |sent: On<SendGamePacketEvent>| {
            let mut record = sending.lock();
            let now = record.began.elapsed();
            match &sent.event().packet {
                ServerboundGamePacket::ClientTickEnd(_) => {
                    record.tick_ends = (record.tick_ends.0 + 1, now);
                }
                ServerboundGamePacket::MovePlayerPos(_)
                | ServerboundGamePacket::MovePlayerPosRot(_)
                | ServerboundGamePacket::MovePlayerStatusOnly(_) => {
                    record.moves = (record.moves.0 + 1, now);
                }
                // One for each batch of chunks, which says nothing of the bot.
                ServerboundGamePacket::ChunkBatchReceived(_) => {}
                packet => record.note(format!("bot sends {packet:?}")),
            }
        });
        let hearing = self.clone();
        app.add_systems(
            Update,
            move |mut packets: MessageReader<ReceiveGamePacketEvent>,
                  bots: Query<&MinecraftEntityId, With<LocalEntity>>| {
                let mut record = hearing.lock();
                let own = bots.single().ok().copied();
                for received in packets.read() {
                    record.heard = (record.heard.0 + 1, record.began.elapsed());
                    if let Some(line) = heard(&received.packet, own) {
                        record.note(format!("server says {line}"));
                    }
                }
            },
        );
        let ticking = self.clone();
        app.add_systems(
            GameTick,
            (move |bots: Query<Keyed, With<LocalEntity>>| {
                let mut record = ticking.lock();
                record.ticks += 1;
                let Ok((state, jumping, sent, loaded, pose)) = bots.single() else {
                    return;
                };
                let keys = Keys {
                    sneak: state.trying_to_crouch,
                    jump: **jumping,
                    sent_sneak: sent.map(|sent| sent.0.shift),
                    loaded,
                    pose: pose.copied(),
                };
                if keys != record.keys {
                    record.keys = keys;
                    record.note(format!("bot's keys: {keys:?}"));
                }
            })
            .after(send_player_input_packet),
        );
    }
}

/// A line for a packet that says something of the bot itself, whose entity is
/// `own`; the rest is only counted.
fn heard(packet: &ClientboundGamePacket, own: Option<MinecraftEntityId>) -> Option<String> {
    Some(match packet {
        ClientboundGamePacket::Login(login) => format!("login as entity {}", login.entity_id),
        ClientboundGamePacket::Respawn(_) => "respawn".to_owned(),
        ClientboundGamePacket::StartConfiguration(_) => "configuration starts".to_owned(),
        ClientboundGamePacket::Disconnect(why) => format!("{why:?}"),
        ClientboundGamePacket::PlayerPosition(to) => format!("{to:?}"),
        ClientboundGamePacket::PlayerAbilities(can) => format!("{can:?}"),
        ClientboundGamePacket::GameEvent(event) => format!("{event:?}"),
        ClientboundGamePacket::SetHealth(health) => format!("{health:?}"),
        ClientboundGamePacket::SetEntityData(data) if Some(data.id) == own => format!("{data:?}"),
        ClientboundGamePacket::SetPassengers(seated) => format!("{seated:?}"),
        _ => return None,
    })
}

/// `future`'s text, or that it took too long: a failure's message must come
/// whatever the server is doing.
pub(crate) async fn or_nothing(future: impl Future<Output = String>) -> String {
    (tokio::time::timeout(Duration::from_secs(10), future).await)
        .unwrap_or_else(|_| "no answer in 10 s".to_owned())
}
