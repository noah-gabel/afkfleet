//! [`Encoder`]: tells a bot's world as pictures, late where it must be and never wrong.

mod names;
mod told;

use core::fmt;
use core::time::Duration;
use std::collections::{BTreeMap, VecDeque};

use chrono::{DateTime, Utc};
use rand::{Rng, RngExt};

use self::names::{Key, Names, Naming};
use self::told::{Told, Undo, nearest};
use super::area::{Area, Cell, ChunkPos, Dimension, InView, Radius, SectionPos};
use super::bytes::Writer;
use super::caps::{
    BLOCK_ENTITIES_EVERY, CHANGES_EVERY, HEARTBEAT, MAX_BLOCK_ENTITIES, MAX_ENTITIES,
    MAX_IN_FLIGHT, MAX_INFLATED, MOVES_EVERY, PICTURE_EVERY, WHOLE_WITHIN,
};
use super::message::{BlockEntities, Change, Changed, Message, Moves, Packet};
use super::name::Name;
use super::section::{Block, Blocks, Section, StateId};
use super::thing::{BlockEntity, Bot, Entity, Moved};
use super::waiting::{Cells, Waiting};
use crate::script::BlockPosition;
use crate::time;

/// The bot's world as it is now, read only while a message is made. fleet-mc reads azalea's own
/// copy of the world through it, so no block is kept twice.
pub trait Scene {
    /// The bot; `None` while it isn't in a world.
    fn bot(&self) -> Option<Bot>;

    /// Whether the chunk is there.
    fn has_chunk(&self, at: ChunkPos) -> bool;

    /// Fills in the blocks of a section of a chunk that's there. What it can't say stays
    /// [`Block::Missing`].
    fn section(&self, at: SectionPos, blocks: &mut Blocks);

    /// One block, as [`section`](Self::section) would fill it in.
    fn block(&self, at: BlockPosition) -> Block;

    /// A state's name and outline; `None` where it has none, and its blocks are missing. It's
    /// asked once a picture.
    fn name(&self, state: StateId) -> Option<Name>;

    /// The entities in the chunks around the bot, at any height, the bot itself among them in
    /// any case. A reader may stop at the nearest [`MAX_ENTITIES`] and count the rest.
    fn entities(&self) -> Listed<Entity>;

    /// The block entities in the chunks around the bot, bounded as [`entities`](Self::entities),
    /// at [`MAX_BLOCK_ENTITIES`].
    fn block_entities(&self) -> Listed<BlockEntity>;
}

/// What a [`Scene`] found, and how many more it only counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<T> {
    /// What it found, in any order.
    pub list: Vec<T>,
    /// How many more there are.
    pub left_out: u32,
}

/// Which [`Draft`] it was, to say what became of it. No other draft ever has the same one,
/// whereas a place in a picture is used again behind a loss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

/// A message that was made and must now go out, in order.
pub struct Draft {
    ticket: Ticket,
    picture: u32,
    place: u32,
    bytes: Vec<u8>,
}

impl fmt::Debug for Draft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Draft")
            .field("ticket", &self.ticket)
            .field("picture", &self.picture)
            .field("place", &self.place)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

impl Draft {
    /// Which draft it is, to say what became of it.
    #[must_use]
    pub const fn ticket(&self) -> Ticket {
        self.ticket
    }

    /// The number of its picture.
    #[must_use]
    pub const fn picture(&self) -> u32 {
        self.picture
    }

    /// Its place in the picture. A picture begins with 0, which is all that anyone between the
    /// agent and the app needs to know of a message.
    #[must_use]
    pub const fn place(&self) -> u32 {
        self.place
    }

    /// Its bytes, at most [`MAX_INFLATED`], to be deflated.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// What a message told, to be told again if it's lost.
enum Carried {
    Begin {
        /// When the picture before began.
        before: Option<DateTime<Utc>>,
    },
    /// [`Message::Enter`] or [`Message::Area`].
    Area,
    Names {
        /// How many names the picture had before.
        before: usize,
    },
    Chunk {
        at: ChunkPos,
        /// Whether the viewers had it before.
        told: bool,
    },
    ChunksGone(Vec<ChunkPos>),
    Changes(Vec<(ChunkPos, Waiting)>),
    Moves {
        undo: Undo<i32>,
        jumped: bool,
        /// Whether it was the first to say that the picture is whole.
        first_whole: bool,
    },
    BlockEntities(Undo<Place>),
}

/// A message on its way: made, and not yet known to have gone out.
struct Flight {
    ticket: Ticket,
    place: u32,
    carried: Carried,
}

/// A chunk of the area.
struct Chunk {
    /// Whether the viewers have it.
    told: bool,
    /// What of it they don't have as it is.
    waiting: Waiting,
    /// When something of it was told last, in messages.
    turn: u64,
}

impl Chunk {
    const fn new() -> Self {
        Self {
            told: false,
            waiting: Waiting::Chunk,
            turn: 0,
        }
    }
}

/// A block's place as a key.
type Place = (i32, i32, i32);

const fn place_of(at: BlockPosition) -> Place {
    (at.x, at.y, at.z)
}

/// What's told in turn, so that nothing that changes all the time keeps the rest waiting.
#[derive(Debug, Clone, Copy)]
enum Lane {
    Moves,
    Chunks,
    Changes,
    BlockEntities,
}

impl Lane {
    const COUNT: usize = 4;

    const fn next(self) -> Self {
        match self {
            Self::Moves => Self::Chunks,
            Self::Chunks => Self::Changes,
            Self::Changes => Self::BlockEntities,
            Self::BlockEntities => Self::Moves,
        }
    }
}

/// Whether a picture must begin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beginning {
    /// The last one goes on.
    No,
    /// Somebody asked for one. The last one goes on until it may begin: once it was whole.
    Asked,
    /// There's none to go on with.
    Needed,
}

/// Tells what's around a bot, for as long as somebody watches it.
///
/// # How a reader of the world drives it
/// 1. At the start, and whenever the bot comes into a world, also into another one of the same
///    name: [`enter`](Self::enter).
/// 2. For whatever changes blocks, a packet or the bot's own client's guess while it mines:
///    [`mark_block`](Self::mark_block), or [`mark_chunk`](Self::mark_chunk) for a chunk that came
///    (anew). A chunk that leaves, entities and block entities need no mark: they're looked at.
///    Where the server puts the bot somewhere: [`mark_jump`](Self::mark_jump).
/// 3. Once all of that is written into the world the [`Scene`] reads: [`settle`](Self::settle).
///    **Until then no message is made,** so none tells a block as it was before a change that is
///    already marked.
/// 4. [`next`](Self::next), while the [`ByteBudget`](super::ByteBudget) allows one, and each
///    draft's fate, however late: [`sent`](Self::sent) or [`lost`](Self::lost). The drafts go
///    out in the order they're made, and what's behind a lost one doesn't.
///
/// A mark holds no value: what's told is what the world has when the message is made. So marking
/// too much costs bytes, and marking a block twice costs nothing.
pub struct Encoder {
    radius: Radius,
    dimension: Option<Dimension>,
    /// Whether everything marked is in the world.
    settled: bool,

    /// The picture's number, and the next message's place in it.
    picture: u32,
    place: u32,
    begun_at: Option<DateTime<Utc>>,
    beginning: Beginning,
    /// The messages on their way, the oldest first.
    in_flight: VecDeque<Flight>,
    /// The next draft's ticket.
    ticket: u64,
    /// Counts what's told, to see what waits longest.
    turn: u64,
    lane: Lane,

    /// The area the viewers have; `None` where that isn't certain, and all is told anew.
    area: Option<Area>,
    names: Names,
    /// Every chunk of the area.
    chunks: BTreeMap<ChunkPos, Chunk>,
    /// Whether the viewers were told that they have every chunk, since the picture or the
    /// world began.
    was_whole: bool,
    changes_at: Option<DateTime<Utc>>,

    /// What the viewers have of the last message of positions; `None` after one was lost.
    moves: Option<(Bot, bool, u32)>,
    entities: Told<i32, Entity>,
    jumped: bool,
    /// When the entities were looked at last, and when a message of positions was made last.
    looked_at: Option<DateTime<Utc>>,
    moved_at: Option<DateTime<Utc>>,

    block_entities: Told<Place, BlockEntity>,
    /// How many the viewers were told are left out; `None` after a message was lost.
    block_entities_left_out: Option<u32>,
    block_entities_at: Option<DateTime<Utc>>,
}

impl fmt::Debug for Encoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Encoder")
            .field("picture", &self.picture)
            .field("place", &self.place)
            .field("in_flight", &self.in_flight.len())
            .field("names", &self.names.len())
            .finish_non_exhaustive()
    }
}

/// Whether something that happens at most once in `every` may happen `now`. After a clock went
/// backwards it may at once, and then again after `every`.
fn is_due(last: Option<DateTime<Utc>>, now: DateTime<Utc>, every: Duration) -> bool {
    last.is_none_or(|last| now < last || time::elapsed(last, now) >= every)
}

/// How many bytes `put` writes.
fn size(put: impl FnOnce(&mut Writer)) -> usize {
    let mut out = Writer::default();
    put(&mut out);
    out.len()
}

/// The most a message takes beside its lists: its kind, its picture and place, a bot and the
/// lists' counts.
const FRAME: usize = 96;
/// The most an entity's number takes, and a block's place.
const ID: usize = 5;
const PLACE: usize = 15;

impl Encoder {
    /// An encoder for a bot somebody begins to watch. `rng` draws the number of the first
    /// picture: a viewer that followed another encoder of the same bot, on an agent that
    /// restarted say, must not take this one's messages for a continuation. And it draws the
    /// first ticket: a late word about another encoder's draft must not be taken for one of
    /// this one's.
    #[must_use]
    pub fn new(radius: Radius, rng: &mut impl Rng) -> Self {
        Self {
            radius,
            dimension: None,
            settled: false,
            picture: rng.random(),
            place: 0,
            begun_at: None,
            beginning: Beginning::Needed,
            in_flight: VecDeque::new(),
            ticket: rng.random(),
            turn: 0,
            lane: Lane::Moves,
            area: None,
            names: Names::default(),
            chunks: BTreeMap::new(),
            was_whole: false,
            changes_at: None,
            moves: None,
            entities: Told::new(),
            jumped: false,
            looked_at: None,
            moved_at: None,
            block_entities: Told::new(),
            block_entities_left_out: Some(0),
            block_entities_at: None,
        }
    }

    /// The bot came into a world: nothing told of the one before is true any more, even where
    /// both have the same name.
    pub fn enter(&mut self, dimension: Dimension) {
        self.dimension = Some(dimension);
        self.area = None;
        self.jumped = true;
        self.settled = false;
    }

    /// Shows this many chunks around the bot's from now on: as many as whoever looks at the most
    /// of them asks for.
    pub const fn set_radius(&mut self, radius: Radius) {
        self.radius = radius;
    }

    /// The block `at` changes.
    pub fn mark_block(&mut self, at: BlockPosition) {
        self.settled = false;
        let section = SectionPos::holding(at);
        if self.area.is_some_and(|area| area.has_section(section))
            && let Some(chunk) = self.chunks.get_mut(&section.chunk)
        {
            chunk.waiting.mark(section.y, Cell::holding(at));
        }
    }

    /// The chunk `at` came, or came anew.
    pub fn mark_chunk(&mut self, at: ChunkPos) {
        self.settled = false;
        if let Some(chunk) = self.chunks.get_mut(&at) {
            chunk.waiting = Waiting::Chunk;
        }
    }

    /// The server puts the bot somewhere, so that the app's camera doesn't glide there.
    pub const fn mark_jump(&mut self) {
        self.settled = false;
        self.jumped = true;
    }

    /// Everything marked until now is written in the world.
    pub const fn settle(&mut self) {
        self.settled = true;
    }

    /// Somebody needs a picture from its beginning: a viewer that joined or fell behind. It
    /// begins no sooner than [`PICTURE_EVERY`] after the last one, and not before that one was
    /// told whole, so that whoever follows it sees all of it at least once: for that it waits
    /// until [`WHOLE_WITHIN`] after the last one began. Until then that one goes on.
    pub const fn begin_anew(&mut self) {
        if matches!(self.beginning, Beginning::No) {
            self.beginning = Beginning::Asked;
        }
    }

    /// How many messages are on their way.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.in_flight.len()
    }

    /// The next message, if there's something to tell. It reads a chunk of the world at most, or
    /// the blocks that changed.
    ///
    /// `None` while marks haven't settled, while [`MAX_IN_FLIGHT`] messages are on their way, and
    /// while the bot is in no world.
    #[must_use = "a message that isn't sent is told to `lost`"]
    pub fn next(&mut self, now: DateTime<Utc>, scene: &impl Scene) -> Option<Draft> {
        if !self.settled || self.in_flight.len() >= MAX_IN_FLIGHT {
            return None;
        }
        let dimension = self.dimension.clone()?;
        let bot = scene.bot()?;
        match self.beginning {
            Beginning::No => {}
            Beginning::Needed if is_due(self.begun_at, now, PICTURE_EVERY) => {
                return Some(self.begin(now, dimension, bot));
            }
            Beginning::Needed => return None,
            Beginning::Asked => {
                let after = if self.was_whole {
                    PICTURE_EVERY
                } else {
                    WHOLE_WITHIN
                };
                if is_due(self.begun_at, now, after) {
                    return Some(self.begin(now, dimension, bot));
                }
            }
        }
        let area = Area::around(bot.position(), &dimension, self.radius, self.area);
        match self.area {
            None => {
                self.show_nothing(area);
                let message = Message::Enter { dimension, area };
                return Some(self.draft(message, Carried::Area));
            }
            Some(before) if before != area => {
                self.move_to(before, area);
                return Some(self.draft(Message::Area(area), Carried::Area));
            }
            Some(_) => {}
        }
        for _ in 0..Lane::COUNT {
            let made = match self.lane {
                Lane::Moves => self.moves(now, scene, bot, area),
                Lane::Chunks => self.chunks(scene, area),
                Lane::Changes => self.changes(now, scene),
                Lane::BlockEntities => self.block_entities(now, scene, bot, area),
            };
            // After names too: they stay told, so the lane needs fewer when its turn comes again.
            self.lane = self.lane.next();
            if let Some((message, carried)) = made {
                return Some(self.draft(message, carried));
            }
        }
        None
    }

    /// The message went out, and with it every one before it of its picture. What a viewer makes
    /// of it is the viewer's.
    ///
    /// Words may come late, twice and in any order: one about a draft that's void or already
    /// known to have gone out changes nothing.
    pub fn sent(&mut self, ticket: Ticket) {
        if let Some(index) = self.flight(ticket) {
            self.in_flight.drain(..=index);
        }
    }

    /// The message didn't go out and never will. Every later one of its picture that was made
    /// until now is void with it, and must not be sent: what they told, names and all, is told
    /// again. Whether a void one is reported too is no matter.
    ///
    /// **Whoever sends knows a void draft by its place:** behind a lost one the next to go out
    /// has the lost one's place again, or begins a picture.
    pub fn lost(&mut self, ticket: Ticket) {
        let Some(index) = self.flight(ticket) else {
            return;
        };
        for flight in self.in_flight.split_off(index).into_iter().rev() {
            self.place = flight.place;
            self.undo(flight.carried);
        }
    }

    /// Where among the messages on their way this one is: nowhere if it's void, went out or is
    /// of an older picture.
    fn flight(&self, ticket: Ticket) -> Option<usize> {
        let same = |flight: &Flight| flight.ticket == ticket;
        self.in_flight.iter().position(same)
    }

    /// Takes back what a lost message told.
    fn undo(&mut self, carried: Carried) {
        match carried {
            Carried::Begin { before } => {
                self.begun_at = before;
                self.beginning = Beginning::Needed;
            }
            // The viewers have another area than what was told since assumes: all of it anew.
            Carried::Area => self.area = None,
            Carried::Names { before } => self.names.truncate(before),
            Carried::Chunk { at, told } => {
                if let Some(chunk) = self.chunks.get_mut(&at) {
                    chunk.told = told;
                    chunk.waiting = Waiting::Chunk;
                }
            }
            Carried::ChunksGone(gone) => {
                for at in gone {
                    if let Some(chunk) = self.chunks.get_mut(&at) {
                        chunk.told = true;
                        chunk.waiting = Waiting::Chunk;
                    }
                }
            }
            Carried::Changes(changes) => {
                for (at, waiting) in changes {
                    if let Some(chunk) = self.chunks.get_mut(&at) {
                        chunk.waiting.merge(waiting);
                    }
                }
            }
            Carried::Moves {
                undo,
                jumped,
                first_whole,
            } => {
                self.entities.undo(undo);
                self.moves = None;
                self.jumped |= jumped;
                self.was_whole &= !first_whole;
            }
            Carried::BlockEntities(undo) => {
                self.block_entities.undo(undo);
                self.block_entities_left_out = None;
            }
        }
    }

    /// Gives the message its place and notes what it told.
    fn draft(&mut self, message: Message, carried: Carried) -> Draft {
        let ticket = Ticket(self.ticket);
        let (picture, place) = (self.picture, self.place);
        self.ticket = self.ticket.wrapping_add(1);
        self.place = place.wrapping_add(1);
        self.turn = self.turn.saturating_add(1);
        self.in_flight.push_back(Flight {
            ticket,
            place,
            carried,
        });
        let packet = Packet {
            picture,
            place,
            message,
        };
        Draft {
            ticket,
            picture,
            place,
            bytes: packet.encode(),
        }
    }

    /// Begins a picture.
    fn begin(&mut self, now: DateTime<Utc>, dimension: Dimension, bot: Bot) -> Draft {
        let area = Area::around(bot.position(), &dimension, self.radius, None);
        self.picture = self.picture.wrapping_add(1);
        self.place = 0;
        self.in_flight.clear();
        self.names = Names::default();
        self.show_nothing(area);
        self.beginning = Beginning::No;
        let before = self.begun_at.replace(now);
        self.draft(
            Message::Begin { dimension, area },
            Carried::Begin { before },
        )
    }

    /// The viewers have this area and nothing in it.
    fn show_nothing(&mut self, area: Area) {
        self.area = Some(area);
        self.chunks = area.chunks().map(|at| (at, Chunk::new())).collect();
        self.was_whole = false;
        self.moves = None;
        self.entities.clear();
        self.block_entities.clear();
        self.block_entities_left_out = Some(0);
        self.lane = Lane::Moves;
        self.changes_at = None;
        self.looked_at = None;
        self.block_entities_at = None;
    }

    /// The viewers have this area and what they had of it before.
    fn move_to(&mut self, before: Area, area: Area) {
        let mut chunks = core::mem::take(&mut self.chunks);
        if !before.same_heights(&area) {
            chunks.clear();
        }
        self.chunks = area
            .chunks()
            .map(|at| (at, chunks.remove(&at).unwrap_or_else(Chunk::new)))
            .collect();
        self.area = Some(area);
    }

    /// The names a message needs that weren't told yet, as the message to send before it.
    fn names_first(&mut self, wanted: Vec<Key>, scene: &impl Scene) -> Option<(Message, Carried)> {
        if wanted.is_empty() {
            return None;
        }
        let before = self.names.len();
        let names = self.names.add(wanted, scene);
        Some((Message::Names(names), Carried::Names { before }))
    }

    /// The bot and the entities, where something of them changed.
    fn moves(
        &mut self,
        now: DateTime<Utc>,
        scene: &impl Scene,
        bot: Bot,
        area: Area,
    ) -> Option<(Message, Carried)> {
        if !is_due(self.looked_at, now, MOVES_EVERY) {
            return None;
        }
        let dimension = self.dimension.as_ref()?;
        let is_bot = |entity: &Entity| entity.id() == bot.id();
        let (near, left_out) = nearest(
            scene.entities(),
            MAX_ENTITIES,
            Entity::id,
            |entity| match area.room_of(entity.spot().section(), dimension) {
                // By the bot's number an app knows which of them the bot is.
                _ if is_bot(entity) => InView::Shown,
                view => view,
            },
            |entity| match entity.spot().square_to(bot.position()) {
                // The nearest of all, also in a crowd on one spot.
                _ if is_bot(entity) => -1.0,
                square => square,
            },
        );
        let gone = self.entities.gone(&near);
        let changed = self.entities.changed(&near);
        let whole = self
            .chunks
            .iter()
            .all(|(at, chunk)| chunk.told || !scene.has_chunk(*at));
        let head = (bot, whole, left_out);
        let same = self.moves == Some(head) && !self.jumped;
        let quiet = same && gone.is_empty() && changed.is_empty();
        if quiet && !is_due(self.moved_at, now, HEARTBEAT) {
            self.looked_at = Some(now);
            return None;
        }

        let mut naming = Naming::new(&self.names);
        let (mut seen, mut moved, mut told) = (Vec::new(), Vec::new(), Vec::new());
        let mut room = MAX_INFLATED - FRAME - ID * gone.len();
        for (id, entity) in changed {
            let before = self.entities.get(*id);
            if before.is_some_and(|before| entity.only_moved_from(before)) {
                let spot = entity.spot();
                let one = Moved { id: *id, spot };
                let Some(left) = room.checked_sub(size(|out| one.put(out))) else {
                    break;
                };
                room = left;
                moved.push(one);
            } else {
                let one = entity.coded(naming.kind(entity.kind()));
                let Some(left) = room.checked_sub(size(|out| one.put(out))) else {
                    break;
                };
                room = left;
                seen.push(one);
            }
            told.push((*id, entity.clone()));
        }
        let wanted = naming.wanted();
        if let Some(names) = self.names_first(wanted, scene) {
            return Some(names);
        }
        self.looked_at = Some(now);
        self.moved_at = Some(now);
        self.moves = Some(head);
        let jumped = core::mem::take(&mut self.jumped);
        let first_whole = whole && !self.was_whole;
        self.was_whole |= whole;
        let undo = self.entities.tell(gone.clone(), told, self.turn);
        let message = Message::Moves(Moves {
            bot,
            jumped,
            whole,
            left_out,
            gone,
            seen,
            moved,
        });
        let carried = Carried::Moves {
            undo,
            jumped,
            first_whole,
        };
        Some((message, carried))
    }

    /// The chunks that left; or the chunk that waits longest to be told whole, the nearest first
    /// among equals.
    fn chunks(&mut self, scene: &impl Scene, area: Area) -> Option<(Message, Carried)> {
        let mut gone = Vec::new();
        for (at, chunk) in &mut self.chunks {
            if chunk.told && !scene.has_chunk(*at) {
                chunk.told = false;
                chunk.waiting = Waiting::Chunk;
                gone.push(*at);
            }
        }
        if !gone.is_empty() {
            return Some((Message::ChunksGone(gone.clone()), Carried::ChunksGone(gone)));
        }
        let (at, _) = self
            .chunks
            .iter()
            .filter(|(at, chunk)| chunk.waiting == Waiting::Chunk && scene.has_chunk(**at))
            .min_by_key(|(at, chunk)| (chunk.turn, at.square_to(area.center())))?;
        let at = *at;

        let mut naming = Naming::new(&self.names);
        let mut sections = Vec::new();
        for y in area.heights() {
            let section = section(scene, SectionPos { chunk: at, y }, &mut naming);
            if !section.is_air() {
                sections.push((y, section));
            }
            if naming.is_full() {
                break;
            }
        }
        let wanted = naming.wanted();
        if let Some(names) = self.names_first(wanted, scene) {
            return Some(names);
        }
        let chunk = self.chunks.get_mut(&at)?;
        let told = core::mem::replace(&mut chunk.told, true);
        chunk.waiting = Waiting::NOTHING;
        chunk.turn = self.turn;
        Some((Message::Chunk { at, sections }, Carried::Chunk { at, told }))
    }

    /// The blocks that changed: chunk by chunk, those that wait longest first, as many as fit.
    fn changes(&mut self, now: DateTime<Utc>, scene: &impl Scene) -> Option<(Message, Carried)> {
        if !is_due(self.changes_at, now, CHANGES_EVERY) {
            return None;
        }
        let mut waiting: Vec<(u64, ChunkPos)> = self
            .chunks
            .iter()
            .filter(|(at, chunk)| chunk.waiting.has_sections() && scene.has_chunk(**at))
            .map(|(at, chunk)| (chunk.turn, *at))
            .collect();
        waiting.sort_unstable();

        let mut naming = Naming::new(&self.names);
        let (mut changes, mut told) = (Vec::new(), Vec::new());
        let mut room = MAX_INFLATED - FRAME;
        for (_, at) in waiting {
            let Some(Waiting::Sections(sections)) =
                self.chunks.get(&at).map(|chunk| &chunk.waiting)
            else {
                continue;
            };
            let own: Vec<Change> = sections
                .iter()
                .map(|(y, cells)| {
                    change(scene, SectionPos { chunk: at, y: *y }, cells, &mut naming)
                })
                .collect();
            // One chunk alone always fits: whole, it takes 197 KB.
            let bytes = own.iter().map(|change| size(|out| change.put(out))).sum();
            let Some(left) = room.checked_sub(bytes) else {
                break;
            };
            room = left;
            changes.extend(own);
            told.push(at);
            if naming.is_full() {
                break;
            }
        }
        if changes.is_empty() {
            return None;
        }
        let wanted = naming.wanted();
        if let Some(names) = self.names_first(wanted, scene) {
            return Some(names);
        }
        self.changes_at = Some(now);
        let mut carried = Vec::new();
        for at in told {
            if let Some(chunk) = self.chunks.get_mut(&at) {
                chunk.turn = self.turn;
                carried.push((at, core::mem::replace(&mut chunk.waiting, Waiting::NOTHING)));
            }
        }
        Some((Message::Changes(changes), Carried::Changes(carried)))
    }

    /// The block entities, where something of them changed.
    fn block_entities(
        &mut self,
        now: DateTime<Utc>,
        scene: &impl Scene,
        bot: Bot,
        area: Area,
    ) -> Option<(Message, Carried)> {
        if !is_due(self.block_entities_at, now, BLOCK_ENTITIES_EVERY) {
            return None;
        }
        let (near, left_out) = nearest(
            scene.block_entities(),
            MAX_BLOCK_ENTITIES,
            |one| place_of(one.at),
            |one| area.view_of(SectionPos::holding(one.at)),
            |one| one.square_to(bot.position()),
        );
        let gone = self.block_entities.gone(&near);
        let changed = self.block_entities.changed(&near);
        let same = self.block_entities_left_out == Some(left_out);
        if same && gone.is_empty() && changed.is_empty() {
            self.block_entities_at = Some(now);
            return None;
        }

        let mut naming = Naming::new(&self.names);
        let (mut seen, mut told) = (Vec::new(), Vec::new());
        let mut room = MAX_INFLATED - FRAME - PLACE * gone.len();
        for (place, block_entity) in changed {
            let one = block_entity.coded(naming.kind(&block_entity.kind));
            let Some(left) = room.checked_sub(size(|out| one.put(out))) else {
                break;
            };
            room = left;
            seen.push(one);
            told.push((*place, block_entity.clone()));
        }
        let wanted = naming.wanted();
        if let Some(names) = self.names_first(wanted, scene) {
            return Some(names);
        }
        self.block_entities_at = Some(now);
        self.block_entities_left_out = Some(left_out);
        let undo = self.block_entities.tell(gone.clone(), told, self.turn);
        let gone = gone
            .into_iter()
            .map(|(x, y, z)| BlockPosition { x, y, z })
            .collect();
        let message = Message::BlockEntities(BlockEntities {
            left_out,
            gone,
            seen,
        });
        Some((message, Carried::BlockEntities(undo)))
    }
}

/// The section `at` as it is now.
fn section(scene: &impl Scene, at: SectionPos, naming: &mut Naming<'_>) -> Section {
    let mut blocks = Blocks::new();
    scene.section(at, &mut blocks);
    blocks.coded(|block| naming.block(block))
}

/// What waits of the section `at`, as it is now.
fn change(scene: &impl Scene, at: SectionPos, waiting: &Cells, naming: &mut Naming<'_>) -> Change {
    let now = match waiting.cells() {
        None => Changed::Whole(section(scene, at, naming)),
        Some(cells) => Changed::Cells(
            cells
                .map(|cell| (cell, naming.block(scene.block(at.block(cell)))))
                .collect(),
        ),
    };
    Change { at, now }
}
