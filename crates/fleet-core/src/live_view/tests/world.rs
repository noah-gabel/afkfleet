//! A bot's world for the tests, an agent that tells it, and viewers that take it.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use chrono::{DateTime, TimeDelta, Utc};
use rand::SeedableRng;
use rand::rngs::StdRng;

use super::super::*;
use crate::script::{BlockPosition, Identifier, Position};

/// A state this world has no name for.
pub(super) const NAMELESS: StateId = StateId(13);

/// The states from here on are rock: one sees through every other one, as through glass, so that
/// a test that isn't about it has nothing hidden.
pub(super) const ROCK: u16 = 50_000;
/// The states from here to [`ROCK`] are open to their sides and a roof to the sky: slabs.
pub(super) const SLAB: u16 = 49_000;

pub(super) type Place = (i32, i32, i32);

pub(super) fn place(at: BlockPosition) -> Place {
    (at.x, at.y, at.z)
}

pub(super) fn block(x: i32, y: i32, z: i32) -> BlockPosition {
    BlockPosition { x, y, z }
}

pub(super) fn chunk(x: i32, z: i32) -> ChunkPos {
    ChunkPos::new(x, z).unwrap()
}

pub(super) fn state(number: u16) -> Block {
    Block::State(StateId(number))
}

/// A kind of rock.
pub(super) fn rock(number: u16) -> Block {
    state(ROCK + number)
}

pub(super) fn state_name(number: u16) -> String {
    format!("test:state[number={number}]")
}

pub(super) fn kind(name: &str) -> Identifier {
    name.parse().unwrap()
}

pub(super) fn point(x: f64, y: f64, z: f64) -> Position {
    Position::try_new(x, y, z).unwrap()
}

pub(super) fn spot(x: f64, y: f64, z: f64) -> Spot {
    Spot::new(point(x, y, z), Angle(0), Angle(0))
}

pub(super) fn cow(id: i32, x: f64) -> Entity {
    Entity::new(id, kind("cow"), [0.9, 1.4], spot(x, 64.0, 0.5))
}

pub(super) fn sign(at: BlockPosition) -> BlockEntity {
    BlockEntity {
        at,
        kind: kind("sign"),
        details: Details::default(),
    }
}

/// A chunk: one block everywhere but in these places.
#[derive(Debug, Clone)]
pub(super) struct Column {
    pub(super) base: Block,
    pub(super) set: BTreeMap<Place, Block>,
}

/// The bot's world, as azalea has it.
#[derive(Debug, Clone)]
pub(super) struct World {
    pub(super) dimension: Dimension,
    pub(super) bot: Option<Bot>,
    pub(super) chunks: BTreeMap<ChunkPos, Column>,
    pub(super) entities: BTreeMap<i32, Entity>,
    pub(super) block_entities: BTreeMap<Place, BlockEntity>,
    /// Which names were asked for, and of which states whether one sees through them.
    pub(super) asked: RefCell<Vec<StateId>>,
    pub(super) asked_open: RefCell<Vec<StateId>>,
    /// Which sections were read whole.
    pub(super) read: RefCell<Vec<SectionPos>>,
}

impl World {
    /// An overworld's height around a bot at x 0.5, y 64, z 0.5, with no chunk there.
    pub(super) fn empty() -> Self {
        Self {
            dimension: Dimension::new(kind("overworld"), -4, 24).unwrap(),
            bot: Bot::new(1, point(0.5, 64.0, 0.5), 0.0, 0.0),
            chunks: BTreeMap::new(),
            entities: BTreeMap::new(),
            block_entities: BTreeMap::new(),
            asked: RefCell::default(),
            asked_open: RefCell::default(),
            read: RefCell::default(),
        }
    }

    /// The same with the chunks up to `reach` around the bot's, all of air.
    pub(super) fn of_air(reach: i32) -> Self {
        let mut world = Self::empty();
        for x in -reach..=reach {
            for z in -reach..=reach {
                world.load(chunk(x, z), Block::Air);
            }
        }
        world
    }

    pub(super) fn load(&mut self, at: ChunkPos, base: Block) {
        let set = BTreeMap::new();
        self.chunks.insert(at, Column { base, set });
    }

    /// Sets a block, where its chunk is there.
    pub(super) fn set(&mut self, at: BlockPosition, block: Block) {
        if let Some(column) = self.chunks.get_mut(&ChunkPos::holding(at)) {
            column.set.insert(place(at), block);
        }
    }

    pub(super) fn walk_to(&mut self, x: f64, y: f64, z: f64) {
        self.bot = Bot::new(1, point(x, y, z), 0.0, 0.0);
    }

    pub(super) fn get(&self, at: BlockPosition) -> Block {
        self.chunks
            .get(&ChunkPos::holding(at))
            .map_or(Block::Missing, |column| {
                *column.set.get(&place(at)).unwrap_or(&column.base)
            })
    }
}

impl Scene for World {
    fn bot(&self) -> Option<Bot> {
        self.bot
    }

    fn has_chunk(&self, at: ChunkPos) -> bool {
        self.chunks.contains_key(&at)
    }

    fn section(&self, at: SectionPos, blocks: &mut Blocks) {
        self.read.borrow_mut().push(at);
        let Some(column) = self.chunks.get(&at.chunk) else {
            return;
        };
        blocks.fill(column.base);
        for ((x, y, z), one) in &column.set {
            let place = block(*x, *y, *z);
            if SectionPos::holding(place) == at {
                blocks.set(Cell::holding(place), *one);
            }
        }
    }

    fn block(&self, at: BlockPosition) -> Block {
        self.get(at)
    }

    fn name(&self, state: StateId) -> Option<Name> {
        self.asked.borrow_mut().push(state);
        let cube = OutlineBox::between([0.0; 3], [1.0; 3]);
        (state != NAMELESS).then(|| Name::of_state(&state_name(state.0), cube).unwrap())
    }

    /// Of the nameless one too: that it's closed is the encoder's to know.
    fn is_open(&self, state: StateId) -> bool {
        self.asked_open.borrow_mut().push(state);
        state.0 < ROCK
    }

    fn lets_sky_through(&self, state: StateId) -> bool {
        state.0 < SLAB
    }

    fn entities(&self, _: &OpenSpace<'_>) -> Listed<Entity> {
        let list = self.entities.values().cloned().collect();
        Listed { list, left_out: 0 }
    }

    fn block_entities(&self, _: &OpenSpace<'_>) -> Listed<BlockEntity> {
        let list = self.block_entities.values().cloned().collect();
        Listed { list, left_out: 0 }
    }
}

pub(super) fn start() -> DateTime<Utc> {
    DateTime::from_timestamp(1_000_000, 0).unwrap()
}

/// An agent that watches a bot for one viewer, the messages it made and the time.
pub(super) struct Rig {
    pub(super) world: World,
    pub(super) encoder: Encoder,
    pub(super) viewer: Viewer,
    pub(super) now: DateTime<Utc>,
    pub(super) made: VecDeque<Draft>,
}

impl Rig {
    /// Watches from now on; nothing was told yet.
    pub(super) fn new(world: World, radius: Radius) -> Self {
        let mut encoder = Encoder::new(radius, &mut StdRng::seed_from_u64(7));
        encoder.enter(world.dimension.clone());
        encoder.settle();
        Self {
            world,
            encoder,
            viewer: Viewer::new(),
            now: start(),
            made: VecDeque::new(),
        }
    }

    /// The same, everything told.
    pub(super) fn told(world: World, radius: Radius) -> Self {
        let mut rig = Self::new(world, radius);
        rig.tell_all();
        assert_eq!(rig.viewer.standing(), Standing::Following);
        rig
    }

    pub(super) fn pass(&mut self, millis: i64) {
        self.now += TimeDelta::milliseconds(millis);
    }

    /// The world changes a block, and the encoder hears of it.
    pub(super) fn change(&mut self, at: BlockPosition, to: Block) {
        self.world.set(at, to);
        self.encoder.mark_block(at);
        self.encoder.settle();
    }

    /// Makes the next message.
    pub(super) fn make(&mut self) -> Option<Packet> {
        let draft = self.encoder.next(self.now, &self.world)?;
        assert!(draft.bytes().len() <= caps::MAX_INFLATED);
        let packet = Packet::decode(draft.bytes()).unwrap();
        assert_eq!(
            (draft.picture(), draft.place()),
            (packet.picture, packet.place)
        );
        self.made.push_back(draft);
        Some(packet)
    }

    /// The next message there is, as an agent comes to it: it asks at every tick.
    pub(super) fn make_soon(&mut self) -> Packet {
        for _ in 0..200 {
            if let Some(packet) = self.make() {
                return packet;
            }
            self.pass(50);
        }
        panic!("there's nothing to tell");
    }

    /// The oldest message goes out, and the viewer takes it.
    pub(super) fn send(&mut self) {
        let draft = self.made.pop_front().unwrap();
        self.encoder.sent(draft.ticket());
        self.viewer.take(draft.bytes()).unwrap();
    }

    /// The oldest message is lost, and with it every one behind it.
    pub(super) fn lose(&mut self) {
        let draft = self.made.pop_front().unwrap();
        self.encoder.lost(draft.ticket());
        let same = |later: &Draft| later.picture() == draft.picture();
        self.made.retain(|later| !same(later));
    }

    /// Makes and sends messages until there's nothing more to tell now, and returns them.
    pub(super) fn tell(&mut self) -> Vec<Message> {
        let mut told = Vec::new();
        while let Some(packet) = self.make() {
            told.push(packet.message);
            self.send();
            assert!(told.len() < 1000, "it never ends");
        }
        told
    }

    /// Tells everything, also what is told only now and then.
    pub(super) fn tell_all(&mut self) -> Vec<Message> {
        let mut told = Vec::new();
        for _ in 0..8 {
            told.extend(self.tell());
            self.pass(1000);
        }
        told
    }

    /// What the viewer has at a block's place, as this world would say it.
    pub(super) fn sees(&self, at: BlockPosition) -> Block {
        seen(&self.viewer, at)
    }
}

/// What [`seen`] says of a hidden block: a state no world has.
pub(super) const HIDDEN: Block = Block::State(StateId(u16::MAX));

/// What `viewer` has at a block's place, as a [`World`] would say it.
pub(super) fn seen(viewer: &Viewer, at: BlockPosition) -> Block {
    match viewer.block(at) {
        Seen::Missing => Block::Missing,
        Seen::Air => Block::Air,
        Seen::Hidden => HIDDEN,
        Seen::Block(name) => {
            let number = name.as_str().strip_prefix("test:state[number=").unwrap();
            assert_eq!(name.outline().len(), 1);
            state(number.strip_suffix(']').unwrap().parse().unwrap())
        }
    }
}

/// Fails unless `viewer` shows `world` as it is: its place, these blocks, every chunk's
/// presence, the entities, the block entities and the bot.
pub(super) fn assert_true(
    viewer: &Viewer,
    world: &World,
    blocks: impl IntoIterator<Item = BlockPosition>,
) {
    let truth = Truth::of(world, &viewer.area().unwrap());
    assert_true_to(&truth, viewer, world, blocks);
}

/// The same, where what's to be seen of the viewer's area is known already.
pub(super) fn assert_true_to(
    truth: &Truth,
    viewer: &Viewer,
    world: &World,
    blocks: impl IntoIterator<Item = BlockPosition>,
) {
    assert_eq!(viewer.standing(), Standing::Following);
    assert_eq!(viewer.dimension(), Some(&world.dimension));
    assert_eq!(viewer.bot(), world.bot);
    assert!(viewer.is_whole());
    let area = viewer.area().unwrap();
    for at in area.chunks() {
        assert_eq!(
            viewer.has_chunk(at),
            world.chunks.contains_key(&at),
            "{at:?}"
        );
    }
    // Nothing is kept of what the picture doesn't show any more.
    let center = area.center();
    for x in -8..=8 {
        for z in -8..=8 {
            let at = chunk(center.x() + x, center.z() + z);
            assert!(area.has_chunk(at) || !viewer.has_chunk(at), "{at:?}");
        }
    }
    for at in blocks {
        let section = SectionPos::holding(at);
        let shown = area.has_section(section) && world.chunks.contains_key(&section.chunk);
        let expected = match world.get(at) {
            _ if !shown => Block::Missing,
            _ if !truth.sees(at) => HIDDEN,
            Block::State(NAMELESS) => Block::Missing,
            block => block,
        };
        assert_eq!(seen(viewer, at), expected, "{at:?}");
    }
    let name = |code: Code| viewer.name(code).unwrap().as_str().to_owned();
    let entities: Vec<_> = world
        .entities
        .values()
        .filter(|entity| entity.id() == 1 || truth.holds(entity))
        .collect();
    // So few are never left out, and what's hidden isn't counted.
    assert_eq!(viewer.left_out(), (0, 0));
    assert_eq!(viewer.entities().count(), entities.len());
    for (has, there) in viewer.entities().zip(entities) {
        assert_eq!(*has, there.coded(*has.kind()));
        assert_eq!(name(*has.kind()), there.kind().as_str());
    }
    let shown = |one: &&BlockEntity| truth.sees(one.at);
    let there: BTreeSet<_> = world
        .block_entities
        .values()
        .filter(shown)
        .map(|one| (place(one.at), one.kind.as_str().to_owned()))
        .collect();
    let has: BTreeSet<_> = viewer
        .block_entities()
        .map(|one| (place(one.at), name(one.kind)))
        .collect();
    assert_eq!(has, there);
}

fn lets_through(block: Block) -> bool {
    match block {
        Block::Missing | Block::State(NAMELESS) => false,
        Block::Air => true,
        Block::State(StateId(number)) => number < ROCK,
    }
}

fn is_roof(block: Block) -> bool {
    matches!(block, Block::State(StateId(SLAB..ROCK)))
}

/// What of a world is open to its bot or to the sky: found cell by cell, as simply as it can be
/// said, to hold the encoder against.
pub(super) struct Truth {
    /// The lowest corner of the picture with a layer of cells around it on every side, and how
    /// many cells that is each way.
    from: [i32; 3],
    size: [i32; 3],
    /// Which of them there's a way to from the bot, or open sky straight above.
    open: Vec<bool>,
    /// The same as a list.
    reached: Vec<usize>,
    /// What [`Self::sees`] says of each, once [`Self::worked_out`] has asked it.
    seen: Option<Vec<bool>>,
}

impl Truth {
    pub(super) fn of(world: &World, area: &Area) -> Self {
        let side = i32::from(area.radius().get()) * 2 + 1;
        let (bottom, top) = (area.heights().min().unwrap(), area.heights().max().unwrap());
        let corner = |middle: i32| (middle - side / 2) * 16 - 1;
        let mut truth = Self {
            from: [
                corner(area.center().x()),
                bottom * 16 - 1,
                corner(area.center().z()),
            ],
            size: [side * 16 + 2, (top - bottom + 1) * 16 + 2, side * 16 + 2],
            open: Vec::new(),
            reached: Vec::new(),
            seen: None,
        };
        let [width, height, depth] = truth.size;
        let whole = |number: i32| usize::try_from(number).unwrap();
        let mut lets = vec![false; whole(width * height * depth)];
        let mut roofs = vec![false; lets.len()];
        for at in area.chunks() {
            let Some(column) = world.chunks.get(&at) else {
                continue;
            };
            for y in 1..height - 1 {
                for z in 0..16 {
                    let first = block(at.x() * 16, truth.from[1] + y, at.z() * 16 + z);
                    let first = truth.index(first).unwrap();
                    lets[first..first + 16].fill(lets_through(column.base));
                    roofs[first..first + 16].fill(is_roof(column.base));
                }
            }
            for ((x, y, z), one) in &column.set {
                if let Some(index) = truth.index(block(*x, *y, *z)) {
                    lets[index] = lets_through(*one);
                    roofs[index] = is_roof(*one);
                }
            }
        }
        // No block can be over the world or under it. But where the picture ends before the
        // world does, nobody knows what's there.
        let lowest = world.dimension.lowest();
        let highest = lowest + i32::from(world.dimension.sections()) - 1;
        for (y, is_end) in [(0, lowest == bottom), (height - 1, highest == top)] {
            for z in 1..depth - 1 {
                let first = whole((y * depth + z) * width);
                lets[first + 1..first + whole(width) - 1].fill(is_end);
            }
        }

        truth.open = vec![false; lets.len()];
        let feet = world.bot.unwrap().position();
        let [x, y, z] = [feet.x(), feet.y(), feet.z()].map(super::super::area::whole);
        // Above the picture and below it is all one room.
        let y = y.clamp(truth.from[1], truth.from[1] + height - 1);
        let stands = [block(x, y, z), block(x, y + 1, z)].map(|at| truth.index(at));
        let mut next: Vec<usize> = Vec::new();
        next.extend(stands.into_iter().flatten().find(|index| lets[*index]));
        let (row, layer) = (whole(width), whole(width * depth));
        while let Some(index) = next.pop() {
            if core::mem::replace(&mut truth.open[index], true) {
                continue;
            }
            truth.reached.push(index);
            // Of the outermost cells none lets through but those at the world's ends.
            let (below, above) = (index.checked_sub(layer), index + layer);
            let beside = [index - 1, index + 1, index - row, index + row, above];
            for index in beside.into_iter().chain(below) {
                if lets.get(index) == Some(&true) && !truth.open[index] {
                    next.push(index);
                }
            }
        }
        truth.light(world, area, &lets, &roofs);
        truth
    }

    /// Straight down from the sky, which begins at the world's own top and not at the picture's.
    fn light(&mut self, world: &World, area: &Area, lets: &[bool], roofs: &[bool]) {
        let layer = usize::try_from(self.size[0] * self.size[2]).unwrap();
        let above = (area.heights().max().unwrap() + 1) * 16;
        let highest = world.dimension.lowest() + i32::from(world.dimension.sections());
        let mut lit = Vec::new();
        for at in area.chunks().filter(|at| world.chunks.contains_key(at)) {
            for (x, z) in (0..256).map(|column| (column % 16, column / 16)) {
                let (x, z) = (at.x() * 16 + x, at.z() * 16 + z);
                let closes = |one| !lets_through(one) || is_roof(one);
                if (above..highest * 16).any(|y| closes(world.get(block(x, y, z)))) {
                    continue;
                }
                let first = self.index(block(x, above - 1, z)).unwrap();
                for index in (layer..=first).rev().step_by(layer) {
                    if lets[index] {
                        lit.push(index);
                    }
                    if !lets[index] || roofs[index] {
                        break;
                    }
                }
            }
        }
        // Over the world it's all sky.
        if highest * 16 == above {
            let upper = lets.len() - layer;
            lit.extend((upper..lets.len()).filter(|index| lets[*index]));
        }
        for index in lit {
            if !core::mem::replace(&mut self.open[index], true) {
                self.reached.push(index);
            }
        }
    }

    fn index(&self, at: BlockPosition) -> Option<usize> {
        let steps = [
            i64::from(at.x) - i64::from(self.from[0]),
            i64::from(at.y) - i64::from(self.from[1]),
            i64::from(at.z) - i64::from(self.from[2]),
        ];
        let size = self.size.map(i64::from);
        let inside = steps
            .iter()
            .zip(size)
            .all(|(at, size)| (0..size).contains(at));
        let index = (steps[1] * size[2] + steps[2]) * size[0] + steps[0];
        inside.then(|| usize::try_from(index).unwrap())
    }

    /// The same with its answers ready, for whoever asks of very many blocks: working them out
    /// costs more than a few answers do.
    pub(super) fn worked_out(mut self) -> Self {
        let mut seen = vec![false; self.open.len()];
        for index in self.seen().filter_map(|at| self.index(at)) {
            seen[index] = true;
        }
        self.seen = Some(seen);
        self
    }

    /// Every block that's to be seen, some of them twice.
    pub(super) fn seen(&self) -> impl Iterator<Item = BlockPosition> {
        let [width, _, depth] = self.size;
        let place = move |index: &usize| {
            let index = i32::try_from(*index).unwrap();
            block(
                self.from[0] + index % width,
                self.from[1] + index / width / depth,
                self.from[2] + index / width % depth,
            )
        };
        let open = self.reached.iter().map(place);
        let near = open.flat_map(|at| around(at).chain([at]));
        near.filter(|at| self.sees(*at))
    }

    /// Whether this cell is open.
    pub(super) fn is_open(&self, at: BlockPosition) -> bool {
        self.index(at).is_some_and(|index| self.open[index])
    }

    /// Whether the block is in the picture, and open or beside an open cell.
    pub(super) fn sees(&self, at: BlockPosition) -> bool {
        if let Some(seen) = &self.seen {
            return self.index(at).is_some_and(|index| seen[index]);
        }
        let inside = |at: i32, way: usize| (1..self.size[way] - 1).contains(&(at - self.from[way]));
        inside(at.x, 0)
            && inside(at.y, 1)
            && inside(at.z, 2)
            && (self.is_open(at) || around(at).any(|at| self.is_open(at)))
    }

    /// Whether one of the cells it stands in is open.
    pub(super) fn holds(&self, entity: &Entity) -> bool {
        let [x, y, z] = entity.spot().at;
        let top = y + i32::from(entity.size()[1]).max(1) - 1;
        let last = self.from[1] + self.size[1] - 1;
        let cells = (y.div_euclid(64)..=top.div_euclid(64)).take(4);
        let cells = cells.map(|y| {
            block(
                x.div_euclid(64),
                y.clamp(self.from[1], last),
                z.div_euclid(64),
            )
        });
        cells.into_iter().any(|at| self.is_open(at))
    }
}

/// The six cells beside one.
pub(super) fn around(at: BlockPosition) -> impl Iterator<Item = BlockPosition> {
    let steps = [
        (-1, 0, 0),
        (1, 0, 0),
        (0, -1, 0),
        (0, 1, 0),
        (0, 0, -1),
        (0, 0, 1),
    ];
    let steps = steps.into_iter();
    steps.map(move |(x, y, z)| {
        block(
            at.x.saturating_add(x),
            at.y.saturating_add(y),
            at.z.saturating_add(z),
        )
    })
}
