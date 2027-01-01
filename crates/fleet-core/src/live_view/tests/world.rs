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
    /// Which names were asked for.
    pub(super) asked: RefCell<Vec<StateId>>,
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

    fn entities(&self) -> Listed<Entity> {
        let list = self.entities.values().cloned().collect();
        Listed { list, left_out: 0 }
    }

    fn block_entities(&self) -> Listed<BlockEntity> {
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

/// What `viewer` has at a block's place, as a [`World`] would say it.
pub(super) fn seen(viewer: &Viewer, at: BlockPosition) -> Block {
    match viewer.block(at) {
        Seen::Missing => Block::Missing,
        Seen::Air => Block::Air,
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
        let shown = area.has_section(SectionPos::holding(at));
        let expected = match world.get(at) {
            _ if !shown => Block::Missing,
            Block::State(NAMELESS) => Block::Missing,
            block => block,
        };
        assert_eq!(seen(viewer, at), expected, "{at:?}");
    }
    let name = |code: Code| viewer.name(code).unwrap().as_str().to_owned();
    // Whoever is over the world's highest block or under its lowest is shown with the section
    // next to it; at another height that isn't shown they're counted.
    let bottom = world.dimension.lowest();
    let top = bottom + i32::from(world.dimension.sections()) - 1;
    let shown_at = |at: BlockPosition| {
        let y = (at.y >> 4).clamp(bottom, top);
        area.heights().any(|shown| shown == y)
    };
    let (entities, cut): (Vec<_>, Vec<_>) = world
        .entities
        .values()
        .map(|entity| (entity, entity.spot().at.map(|part| part.div_euclid(64))))
        .map(|(entity, [x, y, z])| (entity, block(x, y, z)))
        .filter(|(entity, at)| entity.id() == 1 || area.has_chunk(ChunkPos::holding(*at)))
        .partition(|(entity, at)| entity.id() == 1 || shown_at(*at));
    let entities: Vec<_> = entities.into_iter().map(|(entity, _)| entity).collect();
    assert_eq!(viewer.left_out().0, u32::try_from(cut.len()).unwrap());
    assert_eq!(viewer.entities().count(), entities.len());
    for (has, there) in viewer.entities().zip(entities) {
        assert_eq!(*has, there.coded(*has.kind()));
        assert_eq!(name(*has.kind()), there.kind().as_str());
    }
    let shown = |one: &&BlockEntity| area.has_section(SectionPos::holding(one.at));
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
