//! A server with anti-xray, played as Paper's works: whatever it writes into rock, the picture
//! is the one it would be without, message by message (ADR-0076, F10).

use proptest::prelude::*;

use super::super::*;
use super::hidden::{all, in_rock};
use super::world::{Place, ROCK, Rig, SLAB, World, around, block, chunk, rock, state};
use crate::script::BlockPosition;

/// What a server writes into the rock of the chunks it sends.
#[derive(Debug, Clone, Copy)]
struct Fakes {
    /// 1: stone in the place of every ore. 2: ores and holes in the place of every block.
    mode: u8,
    seed: u32,
    /// Only below this height.
    below: i32,
}

/// Every rock of these tests is solid to Paper.
fn is_solid(block: Block) -> bool {
    matches!(block, Block::State(StateId(number)) if number >= ROCK)
}

impl Fakes {
    /// What the server sends of a block when it sends its chunk.
    fn sent(self, truth: &World, at: BlockPosition) -> Block {
        let own = truth.get(at);
        // A block over or under the world, or in a chunk that isn't there, lets look in.
        let closes = |at: BlockPosition| (0..32).contains(&at.y) && is_solid(truth.get(at));
        if at.y >= self.below || !is_solid(own) || !around(at).all(closes) {
            return own;
        }
        if self.mode == 1 {
            return rock(0);
        }
        let mixed = [at.x, at.y, at.z].iter().fold(self.seed, |mixed, along| {
            (mixed ^ along.cast_unsigned())
                .wrapping_mul(0x9E37_79B1)
                .rotate_left(13)
        });
        match mixed % 9 {
            0 => Block::Air,
            ore => rock(u16::try_from(10 + ore).unwrap()),
        }
    }
}

#[derive(Debug, Clone)]
enum Event {
    /// A row of blocks along an axis becomes this.
    Dig(Place, usize, i32, Block),
    /// The server sends a chunk anew, or takes it away.
    Send(ChunkPos),
    Unload(ChunkPos),
    /// The bot goes somewhere, where there's room for it.
    Stand(Place),
    Pass(i64),
}

fn a_place() -> impl Strategy<Value = Place> {
    let side = || prop::sample::select(vec![-16, -2, -1, 0, 1, 2, 3, 4, 7, 15, 16, 31]);
    let height = prop::sample::select(vec![0, 1, 14, 15, 16, 17, 18, 31]);
    (side(), height, side())
}

fn event() -> impl Strategy<Value = Event> {
    let a_chunk = || (-1..=1_i32, -1..=1_i32).prop_map(|(x, z)| chunk(x, z));
    let to = prop_oneof![
        6 => Just(Block::Air),
        3 => (0..4_u16).prop_map(rock),
        1 => Just(state(2)),
        1 => Just(state(SLAB)),
    ];
    prop_oneof![
        12 => (a_place(), 0..3_usize, 1..18_i32, to)
            .prop_map(|(at, axis, length, to)| Event::Dig(at, axis, length, to)),
        2 => a_chunk().prop_map(Event::Send),
        1 => a_chunk().prop_map(Event::Unload),
        2 => a_place().prop_map(Event::Stand),
        3 => prop::sample::select(vec![50, 300, 5100]).prop_map(Event::Pass),
    ]
}

/// A server's world and a bot in it, whose agent knows no more than what the server sent.
struct Played {
    truth: World,
    rig: Rig,
    fakes: Option<Fakes>,
    feet: BlockPosition,
}

impl Played {
    fn new(fakes: Option<Fakes>) -> Self {
        let truth = in_rock();
        let mut played = Self {
            rig: Rig::new(truth.clone(), Radius::One),
            truth,
            fakes,
            feet: block(1, 16, 1),
        };
        for at in played.truth.chunks.clone().into_keys() {
            played.sends(at);
        }
        played
    }

    fn sends(&mut self, at: ChunkPos) {
        let Some(own) = self.truth.chunks.get(&at) else {
            return;
        };
        let mut sent = own.clone();
        if let Some(fakes) = self.fakes {
            for y in 0..2 {
                let section = SectionPos { chunk: at, y };
                for at in Cell::all().map(|cell| section.block(cell)) {
                    let now = fakes.sent(&self.truth, at);
                    if now != self.truth.get(at) {
                        sent.set.insert((at.x, at.y, at.z), now);
                    }
                }
            }
        }
        self.rig.world.chunks.insert(at, sent);
        self.rig.encoder.mark_chunk(at);
    }

    /// A block changes. Where that lets look in, the server sends the true blocks up to two
    /// steps away.
    fn changes(&mut self, at: BlockPosition, to: Block) {
        let opens = is_solid(self.truth.get(at)) && !is_solid(to);
        self.truth.set(at, to);
        let near = opens.then(|| around(at).flat_map(|near| around(near).chain([near])));
        for at in [at].into_iter().chain(near.into_iter().flatten()) {
            self.rig.world.set(at, self.truth.get(at));
            self.rig.encoder.mark_block(at);
        }
    }

    fn happens(&mut self, event: &Event) -> Vec<Message> {
        match *event {
            Event::Dig((x, y, z), axis, length, to) => {
                for step in 0..length {
                    let on = |along: usize, at: i32| if along == axis { at + step } else { at };
                    let at = block(on(0, x), on(1, y), on(2, z));
                    // One that's buried may see a fake in its own place: nobody can tell.
                    if at != self.feet {
                        self.changes(at, to);
                    }
                }
            }
            Event::Send(at) => self.sends(at),
            Event::Unload(at) => {
                if at != ChunkPos::holding(self.feet) {
                    self.truth.chunks.remove(&at);
                    self.rig.world.chunks.remove(&at);
                }
            }
            Event::Stand((x, y, z)) => {
                self.feet = block(x, y, z);
                self.changes(self.feet, Block::Air);
                let [x, y, z] = [x, y, z].map(f64::from);
                self.rig.world.walk_to(x + 0.5, y, z + 0.5);
            }
            Event::Pass(millis) => self.rig.pass(millis),
        }
        self.rig.encoder.settle();
        let told = self.rig.tell();
        // So much that looking at the fakes never has to wait.
        self.rig.pass(200);
        told
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        max_shrink_iters: 200,
        ..ProptestConfig::default()
    })]

    /// Nothing of a fake ever shows, and nothing of it is missed: over openings, closings,
    /// chunks that go and come back, and moves.
    #[test]
    fn a_picture_is_the_same_with_and_without_anti_xray(
        events in prop::collection::vec(event(), 1..30),
        mode in 1..=2_u8,
        seed in any::<u32>(),
        below in prop::sample::select(vec![16, 24, 32]),
    ) {
        let mut with = Played::new(Some(Fakes { mode, seed, below }));
        let mut without = Played::new(None);

        for event in [Event::Pass(1000)].iter().chain(&events) {
            prop_assert_eq!(with.happens(event), without.happens(event));
        }
    }
}

/// The test above would pass if nothing were faked.
#[test]
fn a_server_fakes_what_no_open_side_shows() {
    let sent = |mode| {
        let fakes = Fakes {
            mode,
            seed: 3,
            below: 32,
        };
        Played::new(Some(fakes)).rig.world
    };
    let truth = in_rock();
    let faked = |world: &World, of: Block| {
        let of = all().filter(|at| truth.get(*at) != of && world.get(*at) == of);
        of.count()
    };

    let two = sent(2);
    assert!(
        faked(&two, Block::Air) > 3000,
        "{}",
        faked(&two, Block::Air)
    );
    assert!(faked(&two, rock(11)) > 3000);
    // What's beside the bot's room is as it is.
    let is_wall = |at: &BlockPosition| around(*at).any(|near| truth.get(near) == Block::Air);
    assert!(all().filter(is_wall).all(|at| two.get(at) == truth.get(at)));
    // One, of which every block is stone already.
    assert_eq!(faked(&sent(1), rock(0)), 0);
}
