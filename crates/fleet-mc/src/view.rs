//! The bot's live view: its world as pictures, read on the session's host thread (Plan.md P18.9;
//! ADR-0076).
//!
//! fleet-core's [`Encoder`] decides what is told and when. This module gives it azalea's world
//! ([`Surroundings`]), says what changed in it, and holds back what can't be believed yet:
//!
//! - **What a server's anti-xray hides is made up** until the server says otherwise, which it
//!   does in the tick in which a block goes. So a block that goes, and may have hidden another,
//!   stays until everything the server said with it is in ([`openings`], ADR-0080).
//! - **azalea's own guess counts for nothing** ([`guesses`]): a block the bot mined goes when the
//!   server says so.
//! - **Who is invisible is left out** before anything is counted or named, and so is whoever came
//!   a moment ago: that they're invisible may still be on its way ([`scene`]).
//! - **What a packet nobody could read may have said** stays in doubt, for as long as what it's
//!   about is there ([`doubts`]).
//!
//! **A bot nobody watches costs nothing:** everything is in one component, [`Watch`], which the
//! first look gives the bot and [`LEASE`] without a look takes away again. Without one the
//! systems here skip the frame's packets, and only one that nobody could read leaves a mark.

mod doubts;
mod guesses;
mod openings;
mod scene;
mod states;

use core::time::Duration;

use azalea::Client;
use azalea::app::{App, Plugin, Update};
use azalea::block_update::{QueuedServerBlockUpdates, handle_block_update_event};
use azalea::chunks::handle_receive_chunk_event;
use azalea::core::tick::GameTick;
// The `Component` derive names its crate as `bevy_ecs`, which fleet-mc only
// has through azalea.
use azalea::ecs as bevy_ecs;
use azalea::ecs::component::Component;
use azalea::ecs::entity::Entity;
use azalea::ecs::message::MessageReader;
#[cfg(feature = "fault-injection")]
use azalea::ecs::resource::Resource;
use azalea::ecs::schedule::IntoScheduleConfigs as _;
use azalea::ecs::schedule::common_conditions::any_with_component;
use azalea::ecs::system::{Commands, Query, Res};
use azalea::ecs::world::World;
use azalea::interact::BlockStatePredictionHandler;
use azalea::local_player::WorldHolder;
use azalea::packet::game::ReceiveGamePacketEvent;
use azalea::protocol::packets::game::ClientboundGamePacket;
use azalea::world::WorldName;
use chrono::{DateTime, Utc};
use fleet_core::id::BotId;
use fleet_core::live_view::{ChunkPos, Dimension, Draft, Encoder, ViewAsk};
use fleet_core::script::{BlockPosition, Stopwatch};
use rand::SeedableRng as _;
use rand::rngs::StdRng;
use tracing::{Span, trace};

use self::doubts::LostBlocks;
use self::guesses::Guesses;
use self::openings::{Arrivals, Moment, Newcomers, Openings};
use self::scene::Surroundings;
use crate::menu::Monotonic;
use crate::script::{block, identifier};
use crate::unread::Unread;

/// How many game ticks a bot stays watched after a look: fifteen seconds. Whoever watches looks
/// several times a second, but rests for some seconds while a bot has sent more than it may.
const LEASE: u32 = 300;

/// In a session's App: every block counts as open there, so that the view tells whatever the
/// bot's world holds. It's the slow tests' control, which shows what F10 keeps from being told
/// (ADR-0080).
#[cfg(feature = "fault-injection")]
#[derive(Debug, Resource)]
pub struct NothingHides;

/// On a bot somebody watches: its view.
#[derive(Component)]
pub(crate) struct Watch {
    /// Which watch the encoder is for.
    number: u64,
    encoder: Encoder,
    /// Whether the encoder knows the dimension the bot is in.
    is_placed: bool,
    /// How many game ticks nobody has looked for.
    idle: u32,
    arrivals: Arrivals,
    /// When somebody began to look: what the server said right before may not be whole.
    since: Moment,
    openings: Openings,
    newcomers: Newcomers,
    guesses: Guesses,
    /// The chunks in doubt for good.
    lost: LostBlocks,
    clock: Box<dyn Stopwatch>,
}

impl Watch {
    /// The watch that `ask` begins. `lost` is what was in doubt already.
    fn new(ask: &ViewAsk, dimension: Option<Dimension>, lost: LostBlocks) -> Self {
        let arrivals = Arrivals::default();
        let mut watch = Self {
            number: ask.watch,
            encoder: encoder(ask),
            is_placed: false,
            idle: 0,
            since: arrivals.now(),
            arrivals,
            openings: Openings::default(),
            newcomers: Newcomers::default(),
            guesses: Guesses::default(),
            lost: LostBlocks::default(),
            clock: Box::new(Monotonic::new()),
        };
        watch.enter(dimension);
        watch.lost = lost;
        watch
    }

    /// The bot is in another world, or in one nobody can name: nothing is told of that.
    fn enter(&mut self, dimension: Option<Dimension>) {
        self.is_placed = dimension.is_some();
        if let Some(dimension) = dimension {
            self.encoder.enter(dimension);
        }
        self.openings.clear();
        self.newcomers.clear();
        self.lost = LostBlocks::default();
    }

    fn now(&self) -> DateTime<Utc> {
        fleet_core::time::add(DateTime::<Utc>::UNIX_EPOCH, self.clock.elapsed())
    }

    /// Takes in what the server's `packet` changes. azalea has handled it already, but for the
    /// blocks.
    fn hear(&mut self, packet: &ClientboundGamePacket, dimension: impl Fn() -> Option<Dimension>) {
        self.arrivals.hear();
        match packet {
            ClientboundGamePacket::Login(_) | ClientboundGamePacket::Respawn(_) => {
                self.enter(dimension());
            }
            ClientboundGamePacket::LevelChunkWithLight(chunk) => {
                if let Some(at) = ChunkPos::new(chunk.x, chunk.z) {
                    self.encoder.mark_chunk(at);
                    self.lost.come(at);
                }
            }
            ClientboundGamePacket::ForgetLevelChunk(chunk) => {
                if let Some(at) = ChunkPos::new(chunk.pos.x, chunk.pos.z) {
                    self.forget(at);
                }
            }
            ClientboundGamePacket::PlayerPosition(_) => self.encoder.mark_jump(),
            ClientboundGamePacket::AddEntity(entity) => {
                self.newcomers.come(*entity.id, self.arrivals.now());
            }
            ClientboundGamePacket::RemoveEntities(gone) => {
                for id in &gone.entity_ids {
                    self.newcomers.go(**id);
                }
            }
            _ => {}
        }
    }

    /// A packet came that azalea couldn't read, called `name` if it could tell: whatever it may
    /// have said of a block counts as not known.
    fn lose(&mut self, name: Option<&str>) {
        self.arrivals.hear();
        let tells_blocks = doubts::tells_blocks(name);
        if tells_blocks || name == Some("level_chunk_with_light") {
            self.arrivals.lose();
            self.openings.doubt();
        }
        // What it's about may have opened before anybody looked, and nobody knows where.
        if tells_blocks && !self.arrivals.is_whole(self.since) {
            self.lost.lose_all();
        }
    }

    /// The bot has forgotten the chunk `at`. What opened in it will be as it is when the chunk
    /// comes again; what's in doubt behind that, in a chunk beside, won't.
    fn forget(&mut self, at: ChunkPos) {
        let doubted = self.openings.doubted(Some(at));
        for beside in doubted.into_iter().filter(|chunk| *chunk != at) {
            self.lost.lose(beside);
        }
        self.openings.forget(at);
        self.lost.forget(at);
    }

    /// The watch ends: what stays in doubt without it.
    fn end(&mut self) -> Option<LostBlocks> {
        let mut lost = core::mem::take(&mut self.lost);
        if self.arrivals.is_losing() {
            // What opens next may belong to it, and nobody will have seen where.
            lost.lose_all();
        }
        for chunk in self.openings.doubted(None) {
            lost.lose(chunk);
        }
        (!lost.is_empty()).then_some(lost)
    }

    /// The server changes the block `at` from `old` to `new`.
    fn change(
        &mut self,
        at: BlockPosition,
        old: azalea::block::BlockState,
        new: azalea::block::BlockState,
    ) {
        if states::opens(old, new) {
            if self.openings.open(at, old, self.arrivals.now_of_a_block()) {
                self.encoder.mark_chunk(ChunkPos::holding(at));
            }
            return;
        }
        if states::closes(new) {
            self.openings.close(at);
        }
        // Where something waits, the mark finds what it was.
        self.encoder.mark_block(at);
    }

    /// Says how long `step` took the bot's thread, which began at `begun`: for the tests that
    /// measure it on a real server.
    fn took(&self, step: &str, begun: Duration) {
        let micros = self.clock.elapsed().saturating_sub(begun).as_micros();
        trace!(step, micros = u64::try_from(micros).unwrap_or(u64::MAX));
    }

    /// A game tick ends.
    fn tick(&mut self) {
        self.idle += 1;
        self.arrivals.tick();
        self.newcomers.settle(&self.arrivals);
        let told = self.openings.tell(&self.arrivals);
        for at in told.blocks {
            self.encoder.mark_block(at);
        }
        for at in told.chunks {
            self.encoder.mark_chunk(at);
        }
    }
}

/// A new encoder for the watch that asks. Its numbers come from the watch's own.
fn encoder(ask: &ViewAsk) -> Encoder {
    Encoder::new(ask.radius, &mut StdRng::seed_from_u64(ask.watch))
}

/// The dimension azalea has the bot in; `None` for one no Minecraft world can be.
fn dimension(name: &WorldName, holder: &WorldHolder) -> Option<Dimension> {
    let world = holder.shared.read();
    let sections = u16::try_from(world.chunks.height() / 16).ok()?;
    let name = identifier(&name.to_string());
    Dimension::new(name, world.chunks.min_y() >> 4, sections)
}

/// Keeps a watched bot's view up to date; see the [module docs](self).
pub(crate) struct ViewPlugin {
    pub(crate) bot_id: BotId,
    /// The session's span, for the log.
    pub(crate) span: Span,
}

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        // azalea registers the message too; registering it again is a
        // no-op, and it lets the plugin work on its own.
        app.add_message::<ReceiveGamePacketEvent>()
            .init_resource::<Unread>()
            .add_systems(
                Update,
                // The chunks are there, and the blocks are as they were before the frame.
                (
                    hear,
                    // Every frame, or they'd take an older frame's packets for this one's.
                    doubts::hear_blocks,
                    doubts::hear_looks,
                )
                    .after(handle_receive_chunk_event)
                    .before(handle_block_update_event),
            )
            .add_systems(Update, doubts::warn_once(self.bot_id, self.span.clone()))
            .add_systems(GameTick, tick.run_if(any_with_component::<Watch>));
    }
}

/// What [`hear`] reads and writes of a bot.
type Bots = (
    &'static mut Watch,
    &'static WorldName,
    &'static WorldHolder,
    &'static QueuedServerBlockUpdates,
    &'static BlockStatePredictionHandler,
);

/// Reads the frame's packets for what they change, and azalea's queue for the blocks.
fn hear(
    mut packets: MessageReader<ReceiveGamePacketEvent>,
    unread: Res<Unread>,
    mut bots: Query<Bots>,
) {
    if bots.is_empty() {
        // Or the next watch would begin with a frame from before it.
        packets.clear();
        return;
    }
    let unread = unread.into_inner();
    for received in packets.read() {
        if let Ok((mut watch, name, holder, ..)) = bots.get_mut(received.entity) {
            watch.hear(&received.packet, || dimension(name, holder));
        }
    }
    for (mut watch, _, holder, queued, guessed) in &mut bots {
        let begun = watch.clock.elapsed();
        let blocks = holder.shared.read();
        for (name, _) in unread.counts() {
            watch.lose(name);
        }
        if queued.list.is_empty() {
            continue;
        }
        let said = watch.guesses.of(guessed);
        for (at, new) in &queued.list {
            let old = said.get(at).copied();
            // A chunk the bot doesn't know has no blocks to change.
            if let Some(old) = old.or_else(|| blocks.get_block_state(*at)) {
                watch.change(block(*at), old, *new);
            }
        }
        watch.took("blocks", begun);
    }
}

/// Counts a watched bot's ticks, and ends the watch nobody asks for any more.
fn tick(mut bots: Query<(Entity, &mut Watch)>, mut commands: Commands) {
    for (bot, mut watch) in &mut bots {
        let begun = watch.clock.elapsed();
        watch.tick();
        watch.took("tick", begun);
        if watch.idle > LEASE {
            if let Some(lost) = watch.end() {
                commands.entity(bot).insert(lost);
            }
            commands.entity(bot).remove::<Watch>();
        }
    }
}

/// The next message of the bot's view for whoever asks, if there's something to tell.
pub(crate) fn look(client: &Client, ask: &ViewAsk) -> Option<Draft> {
    look_at(&mut client.ecs.write(), client.entity, ask)
}

fn look_at(world: &mut World, bot: Entity, ask: &ViewAsk) -> Option<Draft> {
    // None while the server configures the bot anew. The ask is heard all the same: it says only
    // once what became of a message.
    let here = (world.get::<WorldName>(bot))
        .zip(world.get::<WorldHolder>(bot))
        .and_then(|(name, holder)| dimension(name, holder));
    // Out of the world for the time of a look, which reads the rest of it.
    let mut watch = match world.get_entity_mut(bot).ok()?.take::<Watch>() {
        Some(watch) if watch.number == ask.watch => watch,
        // What's known of the world holds for the next watch too.
        Some(mut watch) => {
            (watch.number, watch.encoder) = (ask.watch, encoder(ask));
            watch.is_placed = here.is_some();
            if let Some(here) = here {
                watch.encoder.enter(here);
            }
            watch
        }
        None => {
            let lost = world.get_entity_mut(bot).ok()?.take::<LostBlocks>();
            Watch::new(ask, here, lost.unwrap_or_default())
        }
    };
    watch.idle = 0;
    watch.encoder.hear(ask);
    let begun = watch.clock.elapsed();
    let draft = next(&mut watch, world, bot);
    watch.took(if draft.is_some() { "message" } else { "look" }, begun);
    world.get_entity_mut(bot).ok()?.insert(watch);
    draft
}

fn next(watch: &mut Watch, world: &World, bot: Entity) -> Option<Draft> {
    if !watch.is_placed || !watch.arrivals.is_whole(watch.since) {
        return None;
    }
    let blocks = world.get::<WorldHolder>(bot)?.shared.read();
    let scene = Surroundings {
        world,
        bot,
        blocks: &blocks,
        said: watch
            .guesses
            .of(world.get::<BlockStatePredictionHandler>(bot)?),
        openings: &watch.openings,
        newcomers: &watch.newcomers,
        lost: &watch.lost,
        #[cfg(feature = "fault-injection")]
        nothing_hides: world.contains_resource::<NothingHides>(),
    };
    let now = watch.now();
    // A frame has ended, and with it everything azalea does with a packet.
    watch.encoder.settle();
    watch.encoder.next(now, &scene)
}

#[cfg(test)]
mod tests;
