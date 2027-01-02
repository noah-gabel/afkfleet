//! Anything a server with anti-xray may do to the blocks around a corner of four chunks, and
//! anything that may become of its word on the way: no message ever names a block it made up
//! ([`MADE_UP`], which every look in these tests is held against), and whatever was said whole
//! since the last loss is told as it is.

use core::ops::Range;

use azalea::protocol::packets::game::c_section_blocks_update::BlockStateWithPosition;
use proptest::prelude::*;

use super::*;

/// The blocks that change: two to each side of the corner, and four down from the surface.
const SIDE: Range<i32> = 14..18;
const DEEP: Range<i32> = 60..64;
/// How many ticks it takes until all that happened is told, or a picture of so little is whole.
const QUIET: usize = 20;
/// The chunks they're in.
const CHUNKS: [(i32, i32); 4] = [(0, 0), (0, 1), (1, 0), (1, 1)];

/// What becomes of a packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Comes,
    Twice,
    /// Nobody can read it.
    Lost,
    /// A chunk can be read but not stored; anything else is lost.
    Broken,
}

/// How a packet reaches the bot.
#[derive(Debug, Clone, Copy)]
struct Way {
    fate: Fate,
    /// Whether the bot reads it in one frame with the packet before.
    is_joined: bool,
    /// How many of the bot's ticks pass before it otherwise.
    later: usize,
    /// Whether somebody looks right before it.
    is_looked: bool,
}

/// A chunk that the server sends in a tick, after so many of the tick's changes. It writes a chunk
/// at once, and what changed at the tick's end or in the next.
#[derive(Debug, Clone, Copy)]
struct Sent {
    chunk: usize,
    after: usize,
    /// Whether it takes the old one away first.
    is_taken: bool,
}

/// One of the server's ticks, and how its packets reach the bot.
#[derive(Debug, Clone)]
struct Tick {
    changes: Vec<(At, BlockKind)>,
    chunks: Vec<Sent>,
    /// Whether a change is said again behind a chunk that has it already.
    is_repeated: bool,
    /// Which of the packets with changes goes first.
    first: usize,
    /// Each packet's, one after the other.
    ways: Vec<Way>,
    /// Before which of them nothing comes for a long time.
    gap: Option<usize>,
}

#[derive(Debug, Clone)]
enum Event {
    Tick(Tick),
    /// The bot is so far off a chunk that it's taken away.
    Leaves(usize, Way),
    /// The bot comes into the world anew, and its chunks with it.
    Enters(Vec<Way>),
    Passes(usize),
    /// Nobody watches any more, or somebody does again.
    Watch(bool),
}

/// A packet of the server's, and what it's about.
#[derive(Clone)]
struct Word {
    kind: Lost,
    chunk: (i32, i32),
    packet: ClientboundGamePacket,
}

impl Word {
    /// A chunk whose blocks end too early.
    fn broken(mut self) -> Self {
        if let ClientboundGamePacket::LevelChunkWithLight(chunk) = &mut self.packet {
            let buffer = &chunk.chunk_data.buffer;
            chunk.chunk_data.buffer = Arc::new(buffer[..buffer.len() / 2].into());
        }
        self
    }
}

fn a_place() -> impl Strategy<Value = At> {
    (SIDE, DEEP, SIDE)
}

/// Rock, what's rock only to the view or only to the game's collisions, and what's none.
fn a_kind() -> impl Strategy<Value = BlockKind> {
    prop_oneof![
        6 => Just(BlockKind::Air),
        2 => Just(BlockKind::Stone),
        1 => Just(BlockKind::SoulSand),
        2 => Just(BlockKind::Glowstone),
        1 => Just(BlockKind::Glass),
        1 => Just(BlockKind::SlimeBlock),
        1 => Just(BlockKind::Torch),
    ]
}

/// A single block, or a shaft from the surface down.
fn a_change() -> impl Strategy<Value = Vec<(At, BlockKind)>> {
    (a_place(), a_kind(), any::<bool>()).prop_map(|((x, y, z), kind, is_shaft)| {
        let top = if is_shaft { DEEP.end } else { y + 1 };
        (y..top).map(|y| ((x, y, z), kind)).collect()
    })
}

fn a_way() -> impl Strategy<Value = Way> {
    let fate = prop_oneof![
        24 => Just(Fate::Comes),
        1 => Just(Fate::Twice),
        1 => Just(Fate::Lost),
        1 => Just(Fate::Broken),
    ];
    let later = prop_oneof![3 => Just(0), 1 => 1..4_usize];
    (fate, prop::bool::weighted(0.4), later, any::<bool>()).prop_map(
        |(fate, is_joined, later, is_looked)| Way {
            fate,
            is_joined,
            later,
            is_looked,
        },
    )
}

fn a_tick() -> impl Strategy<Value = Tick> {
    let sent = (0..4_usize, 0..8_usize, any::<bool>()).prop_map(|(chunk, after, is_taken)| Sent {
        chunk,
        after,
        is_taken,
    });
    (
        prop::collection::vec(a_change(), 0..4),
        prop::collection::vec(sent, 0..3),
        any::<bool>(),
        0..4_usize,
        prop::collection::vec(a_way(), 8),
        prop::option::weighted(0.1, 1..4_usize),
    )
        .prop_map(|(changes, chunks, is_repeated, first, ways, gap)| Tick {
            changes: changes.concat(),
            chunks,
            is_repeated,
            first,
            ways,
            gap,
        })
}

fn an_event() -> impl Strategy<Value = Event> {
    prop_oneof![
        20 => a_tick().prop_map(Event::Tick),
        2 => (0..4_usize, a_way()).prop_map(|(chunk, way)| Event::Leaves(chunk, way)),
        1 => prop::collection::vec(a_way(), 5).prop_map(Event::Enters),
        6 => (1..12_usize).prop_map(Event::Passes),
        2 => Just(Event::Watch(false)),
        4 => Just(Event::Watch(true)),
    ]
}

fn beside((x, y, z): At) -> [At; 6] {
    [
        (x - 1, y, z),
        (x + 1, y, z),
        (x, y - 1, z),
        (x, y + 1, z),
        (x, y, z - 1),
        (x, y, z + 1),
    ]
}

fn chunk_of_block((x, _, z): At) -> (i32, i32) {
    (x >> 4, z >> 4)
}

/// The blocks that change and those right beside them, as far as there's rock.
fn near() -> impl Iterator<Item = At> {
    (SIDE.start - 1..=SIDE.end).flat_map(|x| {
        (DEEP.start - 1..DEEP.end)
            .flat_map(move |y| (SIDE.start - 1..=SIDE.end).map(move |z| (x, y, z)))
    })
}

/// A world of rock below y 64, as it truly is, behind Paper's anti-xray in mode 2: every block it
/// may hide is an ore to the client.
#[derive(Default)]
struct Paper {
    /// What isn't rock any more.
    blocks: BTreeMap<At, BlockKind>,
    /// The chunks the bot hasn't.
    gone: BTreeSet<(i32, i32)>,
}

impl Paper {
    fn at(&self, at: At) -> BlockKind {
        let rock = if at.1 < DEEP.end {
            BlockKind::Stone
        } else {
            BlockKind::Air
        };
        self.blocks.get(&at).copied().unwrap_or(rock)
    }

    /// Whether it's solid to Paper, which may hide something behind it.
    fn is_solid(&self, at: At) -> bool {
        matches!(self.at(at), BlockKind::Stone | BlockKind::SoulSand)
    }

    /// The chunk as it's sent now.
    fn writes(&self, (x, z): (i32, i32)) -> ClientboundGamePacket {
        let is_hidden =
            |at: At| self.is_solid(at) && beside(at).into_iter().all(|at| self.is_solid(at));
        let blocks: Vec<_> = near()
            .map(|at| {
                let made_up = is_hidden(at).then_some(BlockKind::DiamondOre);
                (at, made_up.unwrap_or_else(|| self.at(at)))
            })
            .collect();
        chunk(x, z, &blocks)
    }

    /// The chunk as a word: the bot has it from now on.
    fn sends(&mut self, at: (i32, i32)) -> Word {
        self.gone.remove(&at);
        Word {
            kind: Lost::Chunk,
            chunk: at,
            packet: self.writes(at),
        }
    }

    fn takes(&mut self, at: (i32, i32)) -> Word {
        self.gone.insert(at);
        Word {
            kind: Lost::Gone,
            chunk: at,
            packet: forget(at.0, at.1),
        }
    }

    /// A block changes. Where it was solid and isn't any more, those beside it are told too.
    fn change(&mut self, at: At, to: BlockKind, told: &mut BTreeSet<At>) {
        let was_solid = self.is_solid(at);
        self.blocks.insert(at, to);
        told.insert(at);
        if was_solid && !self.is_solid(at) {
            told.extend(beside(at).into_iter().filter(|(_, y, _)| *y < DEEP.end));
        }
    }

    /// What it says at a tick's end: for each chunk the bot has, its blocks as they are.
    fn says(&self, told: &BTreeSet<At>) -> Vec<Word> {
        let mut chunks: BTreeMap<(i32, i32), Vec<BlockStateWithPosition>> = BTreeMap::new();
        for at in told {
            let states = chunks.entry(chunk_of_block(*at)).or_default();
            states.push(BlockStateWithPosition {
                pos: ChunkSectionBlockPos::from(pos(*at)),
                state: self.at(*at).into(),
            });
        }
        let known = chunks.into_iter().filter(|(at, _)| !self.gone.contains(at));
        known
            .map(|((x, z), states)| {
                let packet = ClientboundSectionBlocksUpdate {
                    section_pos: ChunkSectionPos::new(x, DEEP.start >> 4, z),
                    states,
                };
                Word {
                    kind: Lost::Blocks,
                    chunk: (x, z),
                    packet: ClientboundGamePacket::SectionBlocksUpdate(packet),
                }
            })
            .collect()
    }
}

/// A server, the bot on it, and somebody who may watch.
struct Play {
    stage: Stage,
    paper: Paper,
    is_watched: bool,
    /// What the bot reads in its next frame, and whether it can.
    frame: Vec<(Word, Fate)>,
    /// The chunks that came in a frame which said nothing else of them before or took them away
    /// after, with no loss since: these must be known.
    sure: BTreeSet<(i32, i32)>,
}

impl Play {
    fn new() -> Self {
        let paper = Paper::default();
        let near: Vec<_> = near()
            .map(|at| {
                let is_surface = at.1 == DEEP.end - 1;
                let made_up = if is_surface {
                    BlockKind::Stone
                } else {
                    BlockKind::DiamondOre
                };
                (at, made_up)
            })
            .collect();
        Self {
            stage: Stage::within(1, &near),
            paper,
            is_watched: false,
            frame: Vec::new(),
            sure: CHUNKS.into(),
        }
    }

    /// The bot reads what has come.
    fn reads(&mut self) {
        let frame = core::mem::take(&mut self.frame);
        if frame.is_empty() {
            return;
        }
        let mut said = BTreeSet::new();
        let (mut is_lost, mut is_entered) = (false, false);
        let mut packets = Vec::new();
        for (word, fate) in frame {
            let at = word.chunk;
            match word.kind {
                Lost::Chunk if said.contains(&at) => _ = self.sure.remove(&at),
                Lost::Chunk => _ = self.sure.insert(at),
                Lost::Gone => _ = self.sure.remove(&at),
                Lost::World => {
                    self.sure.clear();
                    is_entered = true;
                }
                _ => _ = said.insert(at),
            }
            match fate {
                Fate::Comes => packets.push(word.packet),
                Fate::Twice => packets.extend([word.packet.clone(), word.packet]),
                Fate::Broken if word.kind == Lost::Chunk => {
                    self.sure.remove(&at);
                    packets.push(word.broken().packet);
                }
                Fate::Broken | Fate::Lost => {
                    is_lost = true;
                    let world = self.stage.app.world_mut();
                    let mut connection = world.get_mut::<RawConnection>(self.stage.bot).unwrap();
                    let bytes = word.kind.bytes().into_boxed_slice();
                    connection.injected_clientbound_packets.push(bytes);
                }
            }
        }
        self.stage.frame(packets);
        if is_entered {
            let bot = self.stage.bot;
            let world = self.stage.app.world_mut();
            world
                .entity_mut(bot)
                .insert((InLoadedChunk, HasClientLoaded));
        }
        if is_lost {
            self.sure.clear();
        }
    }

    /// A packet reaches the bot, at most `apart` of its ticks after the one before.
    fn comes(&mut self, word: Word, way: &Way, apart: &mut usize) {
        if !way.is_joined {
            self.reads();
            let later = way.later.min(*apart);
            *apart -= later;
            self.passes(later);
            if way.is_looked && self.is_watched {
                self.stage.looks();
            }
        }
        self.frame.push((word, way.fate));
    }

    /// Ticks of the bot's pass, in which the server is heard or not, and somebody looks in each if
    /// anybody does.
    fn ticks_pass(&mut self, ticks: usize, is_heard: bool) {
        if ticks > 0 {
            self.reads();
        }
        for _ in 0..ticks {
            self.stage.frame(is_heard.then(|| ack(0)));
            self.stage.app.world_mut().run_schedule(GameTick);
            self.stage.clock.advance(Duration::from_millis(50));
            if self.is_watched {
                self.stage.looks();
            }
        }
    }

    fn silent(&mut self, ticks: usize) {
        self.ticks_pass(ticks, false);
    }

    fn passes(&mut self, ticks: usize) {
        self.ticks_pass(ticks, true);
    }

    fn watch(&mut self, is_watched: bool) {
        if self.is_watched == is_watched {
            return;
        }
        self.is_watched = is_watched;
        if is_watched {
            self.stage.viewer = Viewer::new();
            self.stage.ask.watch += 1;
            self.stage.ask.fates.clear();
        } else if self
            .stage
            .app
            .world()
            .get::<Watch>(self.stage.bot)
            .is_some()
        {
            // As long as it takes until the watch ends.
            self.stage.watch().idle = LEASE;
            self.silent(1);
        }
    }

    fn happens(&mut self, event: Event) {
        match event {
            Event::Tick(tick) => self.ticks(&tick),
            Event::Leaves(at, way) => {
                let word = self.paper.takes(CHUNKS[at]);
                self.comes(word, &way, &mut 3);
            }
            Event::Enters(ways) => self.enters(&ways),
            Event::Passes(ticks) => self.passes(ticks),
            Event::Watch(is_watched) => self.watch(is_watched),
        }
    }

    /// The bot comes into the world anew: the chunks that nothing happens in are there at once.
    fn enters(&mut self, ways: &[Way]) {
        let about = |kind, packet| Word {
            kind,
            chunk: (8, 8),
            packet,
        };
        let way = Way {
            fate: Fate::Comes,
            ..ways[0]
        };
        let joined = Way {
            is_joined: true,
            ..way
        };
        let mut apart = 3;
        self.comes(about(Lost::World, respawn()), &way, &mut apart);
        self.comes(about(Lost::Place, teleport(FEET)), &joined, &mut apart);
        let around = (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z)));
        for (x, z) in around.filter(|at| !CHUNKS.contains(at)) {
            self.comes(about(Lost::Chunk, chunk(x, z, &[])), &joined, &mut apart);
        }
        for (at, way) in CHUNKS.into_iter().zip(&ways[1..]) {
            let word = self.paper.sends(at);
            self.comes(word, way, &mut apart);
        }
    }

    /// The server's tick: its changes, the chunks it writes in between, and then its word of all
    /// that changed.
    fn ticks(&mut self, tick: &Tick) {
        let (mut told, mut words) = (BTreeSet::new(), Vec::new());
        for count in 0..=tick.changes.len() {
            for sent in &tick.chunks {
                if sent.after.min(tick.changes.len()) == count {
                    let at = CHUNKS[sent.chunk];
                    if sent.is_taken {
                        words.push(self.paper.takes(at));
                    }
                    words.push(self.paper.sends(at));
                    if !tick.is_repeated {
                        told.retain(|block| chunk_of_block(*block) != at);
                    }
                }
            }
            if let Some((at, to)) = tick.changes.get(count) {
                self.paper.change(*at, *to, &mut told);
            }
        }
        let mut last = self.paper.says(&told);
        let first = tick.first % last.len().max(1);
        last.rotate_left(first);
        words.extend(last);

        // A server's tick reaches the bot within three of its own, or after a loss at once.
        let mut apart = if tick.gap.is_some() { 2 } else { 3 };
        let ways = tick.ways.iter().cycle();
        for (index, (word, way)) in words.into_iter().zip(ways).enumerate() {
            if tick.gap == Some(index) {
                self.silent(12);
                apart = 2;
            }
            self.comes(word, way, &mut apart);
        }
    }

    /// Once it's quiet, whoever still watches or begins to sees the world as it is.
    fn ends(mut self) {
        self.reads();
        self.watch(true);
        self.passes(QUIET);
        // What something has closed in stays as it was told for five seconds.
        self.stage.clock.advance(Duration::from_secs(6));
        self.passes(QUIET);
        self.is_as_it_is();
    }

    /// What's hidden has no open sky above it, and something is missing only where the chunk is
    /// gone or nobody has to know it.
    fn is_as_it_is(&self) {
        assert!(self.stage.viewer.is_whole());
        for at in near() {
            let truth = BlockState::from(self.paper.at(at)).to_trait().id();
            let (x, y, z) = at;
            let is_lit = (y + 1..DEEP.end)
                .all(|y| matches!(self.paper.at((x, y, z)), BlockKind::Air | BlockKind::Glass));
            let is_known = self.sure.contains(&chunk_of_block(at));
            let sees = self.stage.sees(at);
            let is_right = match &*sees {
                "missing" => !is_known,
                "hidden" => !is_lit,
                _ => sees == truth,
            };
            assert!(is_right, "{at:?}: {sees} for {truth}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        max_shrink_iters: 400,
        ..ProptestConfig::default()
    })]

    /// Whatever opens, closes, comes and goes, in whatever order the server says it, however the
    /// network parts that, and whatever of it nobody can read, watched or not.
    #[test]
    fn nothing_the_server_made_up_is_ever_told(
        is_watched in any::<bool>(),
        events in prop::collection::vec(an_event(), 1..10),
    ) {
        let mut play = Play::new();
        play.watch(is_watched);
        if is_watched {
            play.passes(QUIET);
        }
        for event in events {
            play.happens(event);
        }
        play.ends();
    }
}
