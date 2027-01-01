//! Which block states the open space goes through.

use super::super::encoder::Scene;
use super::super::section::{Block, StateId};

/// Which states one can see through, each asked once.
pub(super) struct States {
    known: Box<[u64; 1024]>,
    open: Box<[u64; 1024]>,
}

impl States {
    pub(super) fn new() -> Self {
        Self {
            known: Box::new([0; 1024]),
            open: Box::new([0; 1024]),
        }
    }

    pub(super) fn is_open(&mut self, block: Block, scene: &impl Scene) -> bool {
        let state = match block {
            Block::Missing => return false,
            Block::Air => return true,
            Block::State(state) => state,
        };
        let StateId(number) = state;
        let (index, bit) = (usize::from(number / 64), 1_u64 << (number % 64));
        let (Some(known), Some(open)) = (self.known.get_mut(index), self.open.get_mut(index))
        else {
            return false;
        };
        if *known & bit == 0 {
            *known |= bit;
            // Nobody knows what a state without a name is.
            if scene.is_open(state) && scene.name(state).is_some() {
                *open |= bit;
            }
        }
        *open & bit != 0
    }
}
