//! Which block states the open space goes through, and which the sky's light.

use super::super::encoder::Scene;
use super::super::section::{Block, StateId};

/// Which states are open, and which of those to the sky's light too, each asked once.
pub(super) struct States {
    known: Box<[u64; 1024]>,
    open: Box<[u64; 1024]>,
    clear: Box<[u64; 1024]>,
}

impl States {
    pub(super) fn new() -> Self {
        Self {
            known: Box::new([0; 1024]),
            open: Box::new([0; 1024]),
            clear: Box::new([0; 1024]),
        }
    }

    pub(super) fn is_open(&mut self, block: Block, scene: &impl Scene) -> bool {
        self.ask(block, scene).0
    }

    /// Whether it's open, and the sky's light falls on below it.
    pub(super) fn is_clear(&mut self, block: Block, scene: &impl Scene) -> bool {
        self.ask(block, scene).1
    }

    /// Whether it's open, and whether it's clear.
    fn ask(&mut self, block: Block, scene: &impl Scene) -> (bool, bool) {
        let state = match block {
            Block::Missing => return (false, false),
            Block::Air => return (true, true),
            Block::State(state) => state,
        };
        let StateId(number) = state;
        let (index, bit) = (usize::from(number / 64), 1_u64 << (number % 64));
        let all = [&mut self.known, &mut self.open, &mut self.clear];
        let [Some(known), Some(open), Some(clear)] = all.map(|states| states.get_mut(index)) else {
            return (false, false);
        };
        if *known & bit == 0 {
            *known |= bit;
            // Nobody knows what a state without a name is.
            if scene.is_open(state) && scene.name(state).is_some() {
                *open |= bit;
                if scene.lets_sky_through(state) {
                    *clear |= bit;
                }
            }
        }
        (*open & bit != 0, *clear & bit != 0)
    }
}
