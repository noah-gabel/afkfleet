//! How much a scene looks at to find block entities and entities: how many there are is a
//! server's choice, and the bot plays on the same thread (`caps.rs`, `WORK_…`).

use std::cell::{Cell as Count, RefCell};
use std::collections::BTreeSet;

use chrono::{DateTime, TimeDelta, Utc};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rstest::rstest;

use super::super::caps::{MAX_BLOCK_ENTITIES, WORK_A_LOOK, WORK_A_SECOND, WORK_AT_ONCE};
use super::super::*;
use super::world::*;
use crate::script::BlockPosition;

/// What it costs at least to look at a section block by block, and to read a text.
const A_SECTION: u32 = 8;
const A_TEXT: u32 = 3;

/// A world with a sign in the same cells of every section, as a reader of a game's world looks
/// for them, and a crowd on one spot.
struct Full {
    world: World,
    cells: Vec<Cell>,
    crowd: i32,
    /// The sections that were asked for their signs, and how many of the crowd were looked at.
    asked: RefCell<Vec<SectionPos>>,
    looked_at: Count<u32>,
    /// How many have a text over them, and how many of those were read.
    texts: usize,
    read: Count<u32>,
}

impl Full {
    fn new(world: World, cells: impl IntoIterator<Item = u16>, crowd: i32) -> Self {
        Self {
            world,
            cells: cells.into_iter().filter_map(Cell::new).collect(),
            crowd,
            asked: RefCell::default(),
            looked_at: Count::default(),
            texts: 0,
            read: Count::default(),
        }
    }
}

impl Scene for Full {
    fn bot(&self) -> Option<Bot> {
        self.world.bot()
    }

    fn has_chunk(&self, at: ChunkPos) -> bool {
        self.world.has_chunk(at)
    }

    fn section(&self, at: SectionPos, blocks: &mut Blocks) {
        self.world.section(at, blocks);
    }

    fn block(&self, at: BlockPosition) -> Block {
        self.world.block(at)
    }

    fn name(&self, state: StateId) -> Option<Name> {
        self.world.name(state)
    }

    fn is_open(&self, state: StateId) -> bool {
        self.world.is_open(state)
    }

    fn lets_sky_through(&self, state: StateId) -> bool {
        self.world.lets_sky_through(state)
    }

    fn entities(&self, space: &OpenSpace<'_>) -> Listed<Entity> {
        let crowd = 2..self.crowd;
        let looked_at = crowd.take_while(|_| space.may_look_at_one());
        let list: Vec<_> = looked_at.map(|id| cow(id, 3.5)).collect();
        for _ in list.iter().take(self.texts) {
            space.reads_a_text();
            self.read.set(self.read.get() + 1);
        }
        let more = u32::try_from(list.len()).unwrap();
        self.looked_at.set(self.looked_at.get() + more);
        Listed { list, left_out: 0 }
    }

    fn block_entities(&self, space: &OpenSpace<'_>) -> Listed<BlockEntity> {
        let of_section = |at| {
            self.asked.borrow_mut().push(at);
            Some(self.cells.clone())
        };
        space.block_entities(of_section, |at| Some(sign(at)))
    }
}

/// A bot that is told of the world all the time, 50 ms a tick.
struct Followed {
    scene: Full,
    encoder: Encoder,
    viewer: Viewer,
    now: DateTime<Utc>,
}

impl Followed {
    fn new(scene: Full) -> Self {
        let mut encoder = Encoder::new(Radius::Two, &mut StdRng::seed_from_u64(5));
        encoder.enter(scene.world.dimension.clone());
        encoder.settle();
        Self {
            scene,
            encoder,
            viewer: Viewer::new(),
            now: start(),
        }
    }

    fn ticks(&mut self, ticks: usize, mut each: impl FnMut(&mut Self)) {
        for _ in 0..ticks {
            each(self);
            self.encoder.settle();
            while let Some(draft) = self.encoder.next(self.now, &self.scene) {
                self.encoder.sent(draft.ticket());
                self.viewer.take(draft.bytes()).unwrap();
            }
            self.now += TimeDelta::milliseconds(50);
        }
    }

    fn signs(&self) -> BTreeSet<Place> {
        self.viewer
            .block_entities()
            .map(|one| place(one.at))
            .collect()
    }
}

fn chunks() -> impl Iterator<Item = ChunkPos> {
    (-2..=2).flat_map(|x| (-2..=2).map(move |z| chunk(x, z)))
}

/// Of a world of signs the nearest are told, exactly those, and nobody looks at all the others
/// for it: that took a quarter of a second, each second.
#[test]
fn a_world_full_of_block_entities_is_looked_at_only_near_the_bot() {
    let mut it = Followed::new(Full::new(World::of_air(2), 0..4096, 0));
    it.ticks(60, |_| {});

    let apart = |(x, y, z): Place| {
        let (x, y, z) = (f64::from(x) - 0.5, f64::from(y) - 64.0, f64::from(z) - 0.5);
        x * x + y * y + z * z
    };
    let told = it.signs();
    assert_eq!(told.len(), MAX_BLOCK_ENTITIES);
    let farthest = told.iter().map(|at| apart(*at)).fold(0.0, f64::max);
    let near =
        (-20..20).flat_map(|x| (44..84).flat_map(move |y| (-20..20).map(move |z| (x, y, z))));
    let nearer = near.filter(|at| apart(*at) < farthest);
    assert!(nearer.into_iter().all(|at| told.contains(&at)));
    assert!(it.viewer.left_out().1 > 0);

    // Three seconds, and each time the sections in reach of the 2,048th: eight blocks.
    let asked = it.scene.asked.borrow().len();
    assert!(asked <= 4 * 27, "{asked}");
}

/// Nothing is looked for where nothing of it may be told.
#[test]
fn a_section_that_shows_nothing_isnt_asked_for_its_block_entities() {
    let mut world = World::empty();
    for at in chunks() {
        world.load(at, rock(0));
    }
    for at in [block(0, 64, 0), block(0, 65, 0)] {
        world.set(at, Block::Air);
    }
    let mut it = Followed::new(Full::new(world, 0..4096, 0));
    it.ticks(60, |_| {});

    let asked: BTreeSet<_> = it.scene.asked.borrow().iter().copied().collect();
    // The bot's two cells lie in a section's corner, and the sky shows the world's highest layer.
    let beside = [(0, 64, 0), (-1, 64, 0), (0, 64, -1), (0, 63, 0)];
    let beside = beside.map(|(x, y, z)| SectionPos::holding(block(x, y, z)));
    let highest = chunks().map(|chunk| SectionPos { chunk, y: 19 });
    assert_eq!(asked, highest.chain(beside).collect());
}

/// One in each section of the whole picture: then there's no end to looking but the work that
/// one look may be. What's farther off isn't told, and the rest is complete.
#[test]
fn looking_for_block_entities_is_bounded_for_one_look() {
    let mut it = Followed::new(Full::new(World::of_air(2), [2000], 0));
    it.ticks(60, |_| {});

    let most = usize::try_from(WORK_A_LOOK / A_SECTION).unwrap();
    let told = it.signs().len();
    assert!(told > most / 2 && told <= most + 1, "{told} of {most}");
    assert_eq!(it.viewer.left_out().1, 0);
    let asked = it.scene.asked.borrow().len();
    assert!(asked <= 4 * told, "{asked}");
}

/// A crowd without end, and the picture still follows: as many are looked at as one look may
/// cost.
#[test]
fn looking_at_entities_is_bounded_for_one_look() {
    let mut it = Followed::new(Full::new(World::of_air(2), [], 100_000));
    it.ticks(200, |_| {});

    assert!(it.viewer.is_whole());
    assert!(it.viewer.entities().count() > 500);
    // Five times a second for ten seconds.
    let looked_at = it.scene.looked_at.get();
    assert!(looked_at <= 50 * 3 * WORK_A_LOOK, "{looked_at}");
}

/// What's looked at for entities and block entities comes out of the same second's work as
/// everything else, though each alone stays below it.
#[rstest]
#[case::a_crowd_without_end(100_000, 0)]
#[case::a_crowd_with_texts_over_it(2_000, 2_000)]
fn looking_for_things_is_work_like_any_other(#[case] crowd: i32, #[case] texts: usize) {
    let mut scene = Full::new(World::of_air(2), [2000], crowd);
    scene.texts = texts;
    let mut it = Followed::new(scene);
    it.ticks(2_000, |_| {});

    let sections = it.scene.world.read.borrow().len() + it.scene.asked.borrow().len();
    let spent = A_SECTION * u32::try_from(sections).unwrap()
        + it.scene.looked_at.get() * 3 / 8
        + A_TEXT * it.scene.read.get();
    let may = WORK_AT_ONCE + 100 * WORK_A_SECOND + 4 * WORK_A_LOOK;
    assert!(spent <= may, "{spent} of {may}");
}

/// Every chunk has blocks no other one has, as on a generated surface: the names go first, and
/// the chunk that needed them right behind, as it was made.
#[test]
fn a_chunk_with_new_names_is_made_once() {
    let mut world = World::empty();
    for (at, number) in chunks().zip(100..) {
        world.load(at, state(number));
    }
    let mut it = Followed::new(Full::new(world, [], 0));
    it.ticks(60, |_| {});

    assert!(it.viewer.is_whole());
    let mut read = it.scene.world.read.borrow().clone();
    let all = read.len();
    read.sort_unstable();
    read.dedup();
    // Once to see what's open there, and once to tell it.
    assert_eq!((read.len(), all), (600, 1200));
}

/// What happens between a message of names and the chunk that waits behind it.
#[derive(Debug, Clone, Copy)]
enum Between {
    Nothing,
    /// A block of it changes.
    Block,
    /// The server sends it anew, with others.
    Anew,
    /// It leaves, and nobody marks that: what was open of it is closed then.
    Leaves,
    /// The same where nothing of it was open.
    LeavesRock,
    /// A wall hides what was seen of it.
    Wall,
    /// The bot is put where it can't see it.
    Moves,
    /// The names never went out.
    Lost,
    /// The bot walks on, and the picture with it.
    Walks,
    /// Somebody needs a picture from its beginning, or the bot comes into another world.
    Picture,
    World,
}

/// A chunk that waits behind its names is told only as it is when it goes out. The bot stands in
/// a room in the rock, and behind a door lies the chunk with the new blocks.
#[rstest]
fn a_chunk_behind_its_names_is_told_as_it_is_then(
    #[values(
        Between::Nothing,
        Between::Block,
        Between::Anew,
        Between::Leaves,
        Between::LeavesRock,
        Between::Wall,
        Between::Moves,
        Between::Lost,
        Between::Walks,
        Between::Picture,
        Between::World
    )]
    between: Between,
) {
    let mut world = World::empty();
    for at in chunks() {
        world.load(at, rock(0));
    }
    // A corridor along x from the bot to or into the next chunk, and a room of its own beside it.
    let is_rock = matches!(between, Between::LeavesRock);
    for x in 0..if is_rock { 16 } else { 24 } {
        for y in [64, 65] {
            world.set(block(x, y, 0), Block::Air);
            world.set(block(x.min(3), y, 8), Block::Air);
        }
    }
    let mut rig = Rig::told(world, Radius::One);
    let next = chunk(1, 0);
    let (lamp, new) = if is_rock {
        (block(16, 64, 0), rock(7))
    } else {
        (block(20, 64, 0), state(7))
    };

    // The next chunk comes anew, with a block that has no name yet.
    rig.world.set(lamp, new);
    rig.encoder.mark_chunk(next);
    rig.encoder.settle();
    rig.pass(1000);
    while !matches!(rig.make_soon().message, Message::Names(_)) {
        rig.send();
    }
    match between {
        Between::Nothing | Between::Lost => {}
        Between::Block => rig.change(lamp, Block::Air),
        Between::Anew => {
            rig.world.set(lamp, Block::Air);
            rig.encoder.mark_chunk(next);
            rig.encoder.settle();
        }
        Between::Leaves | Between::LeavesRock => _ = rig.world.chunks.remove(&next),
        Between::Wall => {
            rig.world.set(block(10, 65, 0), rock(0));
            rig.change(block(10, 64, 0), rock(0));
            rig.encoder.mark_block(block(10, 65, 0));
            rig.encoder.settle();
        }
        Between::Moves => rig.world.walk_to(1.5, 64.0, 8.5),
        Between::Walks => rig.world.walk_to(20.5, 64.0, 0.5),
        Between::Picture => {
            rig.encoder.begin_anew();
            rig.pass(5000);
        }
        Between::World => {
            rig.encoder.enter(rig.world.dimension.clone());
            rig.encoder.settle();
        }
    }
    if matches!(between, Between::Lost) {
        rig.lose();
    } else {
        rig.send();
    }

    let mut comes = false;
    for _ in 0..20 {
        while let Some(packet) = rig.make() {
            rig.send();
            if let Message::Chunk { at, .. } = packet.message
                && at == next
            {
                comes = true;
                let shown = match between {
                    Between::Nothing
                    | Between::Lost
                    | Between::Walks
                    | Between::Picture
                    | Between::World => new,
                    Between::Block | Between::Anew => Block::Air,
                    Between::Wall | Between::Moves => HIDDEN,
                    Between::Leaves | Between::LeavesRock => panic!("it's gone"),
                };
                assert_eq!(rig.sees(lamp), shown);
            }
        }
        rig.pass(300);
    }
    let is_gone = matches!(between, Between::Leaves | Between::LeavesRock);
    assert_eq!(comes, !is_gone);
}
