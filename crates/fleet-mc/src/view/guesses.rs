//! What the server last said of the blocks azalea changed by itself: [`Guesses`] (Plan.md P18.9).
//!
//! azalea breaks a mined block in its own copy of the world before the server has said so, as a
//! vanilla client does, and takes it back if the server doesn't agree. What's behind it may be
//! made up until then, so the view doesn't go by the guess. azalea keeps the server's word beside
//! it and hands it out in one way only: it writes it into a world. This one takes note.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use azalea::block::BlockState;
use azalea::core::position::{BlockPos, ChunkPos};
use azalea::interact::BlockStatePredictionHandler;
use azalea::world::chunk::storage::ChunkStorageTrait;
use azalea::world::{Chunk, ChunkStorage, World};
use parking_lot::RwLock;

type Notes = HashMap<BlockPos, BlockState>;

/// A world without a block that takes note of whatever is written into it.
#[derive(Clone, Default)]
struct Notepad(Arc<Mutex<Notes>>);

impl ChunkStorageTrait for Notepad {
    fn min_y(&self) -> i32 {
        0
    }

    fn height(&self) -> u32 {
        0
    }

    fn get(&self, _: &ChunkPos) -> Option<Arc<RwLock<Chunk>>> {
        None
    }

    fn upsert(&mut self, _: ChunkPos, chunk: Chunk) -> Arc<RwLock<Chunk>> {
        Arc::new(RwLock::new(chunk))
    }

    fn chunks(&self) -> Box<[&ChunkPos]> {
        Box::default()
    }

    fn clone_box(&self) -> Box<dyn ChunkStorageTrait> {
        Box::new(self.clone())
    }

    /// Air, and azalea writes the server's word only where it's another.
    fn get_block_state(&self, pos: BlockPos) -> Option<BlockState> {
        self.set_block_state(pos, BlockState::AIR);
        Some(BlockState::AIR)
    }

    fn set_block_state(&self, pos: BlockPos, state: BlockState) -> Option<BlockState> {
        let mut notes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        notes.insert(pos, state)
    }
}

/// Asks azalea for what the server said where azalea guessed.
pub(super) struct Guesses {
    notes: Arc<Mutex<Notes>>,
    world: World,
}

impl Default for Guesses {
    fn default() -> Self {
        let pad = Notepad::default();
        Self {
            notes: Arc::clone(&pad.0),
            world: World {
                chunks: ChunkStorage::new_with(Box::new(pad)),
                ..World::default()
            },
        }
    }
}

impl Guesses {
    /// The server's last word at every place where azalea's world holds a guess.
    pub(super) fn of(&self, azaleas: &BlockStatePredictionHandler) -> Notes {
        azaleas.clone().end_prediction_up_to(u32::MAX, &self.world);
        core::mem::take(&mut *self.notes.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
mod tests {
    use azalea::Vec3;
    use azalea::registry::builtin::BlockKind;

    use super::*;

    /// Air is a word as any other: azalea's guess may be that something is there.
    #[test]
    fn the_servers_word_is_known_wherever_azalea_guessed_and_stays_with_azalea() {
        let mut azaleas = BlockStatePredictionHandler::default();
        let (stone, air, guesses) = (
            BlockPos::new(1, 2, 3),
            BlockPos::new(4, 5, 6),
            Guesses::default(),
        );
        azaleas.start_predicting();
        azaleas.retain_known_server_state(stone, BlockKind::Stone.into(), Vec3::ZERO);
        azaleas.start_predicting();
        azaleas.retain_known_server_state(air, BlockState::AIR, Vec3::ZERO);

        let said = HashMap::from([(stone, BlockKind::Stone.into()), (air, BlockState::AIR)]);
        assert_eq!(guesses.of(&azaleas), said);
        assert_eq!(guesses.of(&azaleas), said, "asked again");
    }
}
