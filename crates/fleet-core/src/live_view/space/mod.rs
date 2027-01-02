//! [`Space`]: what of a bot's surroundings a player could see, from there or under open sky.
//!
//! Many servers write fake ores and fake holes into rock (Paper's anti-xray does), and every
//! server sends caves and chests no player has found. So a picture tells only the **open space**
//! and what stands beside it, and a cell is open in two ways:
//! - **a way leads to it from the bot,** whose own cells it begins in, through blocks one can see
//!   through or that don't fill their cube ([`Scene::is_open`]);
//! - **it has open sky straight above it,** from the world's own top down ([`sky`]), through
//!   those of them that are no roof ([`Scene::lets_sky_through`]). That's what a map shows,
//!   wherever the bot is. No way goes on from there: a cave whose mouth is on the surface is
//!   hidden to a bot that isn't joined to it.
//!
//! Nothing else begins open space: not a hole, not the picture's edge, and not its upper one
//! where the world goes on above it.
//!
//! **Why no fake is ever in it.** Paper writes a fake only into a block that it calls solid and
//! whose six neighbours it calls solid, all of them as they truly are. The bot's own cell is
//! truly open, so none of its neighbours is a fake; each of those that's open is truly open,
//! because no state counts as open here that Paper calls solid; and so on, cell by cell. Down
//! from the sky it's the same: Paper leaves the world's highest layer as it is, looks at the
//! true block above its height limit, and takes what it doesn't know for see-through.
//!
//! How it's found: each section's see-through cells are joined into [`Parts`] once, and the way
//! from the bot is a walk over parts. Then the light falls into each chunk, section by section.
//! A section is read only when the walk or the light arrives at it, so what lies under the
//! ground costs nothing. Whatever changes what one can see through is looked at and walked again
//! before anything more is told; what that may cost is bounded by [`Effort`].
//! The space ends where the picture does: a straight look at something in the picture never
//! leaves it, so nothing is lost by that but a cave whose only way in leads around outside.
//!
//! **In doubt it's closed:** a chunk that isn't there, a block the reader can't say, a section
//! that changed and wasn't looked at yet.

mod bits;
mod grid;
mod parts;
mod sky;
mod states;

use core::cmp::Reverse;
use std::collections::VecDeque;
use std::sync::Arc;

use chrono::{DateTime, Utc};

pub(super) use self::bits::{Bits, Mask};
use self::grid::{Grid, Place};
use self::parts::{PartSet, Parts, Side};
use self::sky::{Columns, High, Light};
use self::states::States;
use super::area::{Area, Cell, ChunkPos, Dimension, SectionPos, block_at};
use super::budget::Effort;
use super::caps::{MOST_PARTS, WHOLE_SECTION, WORK_A_LOOK};
use super::encoder::Scene;
use super::section::{Block, Blocks};
use super::thing::{Entity, Spot};
use crate::script::{BlockPosition, Position};

/// What looking costs, in units of [`Effort`]: a whole section, the same once more where it has
/// roofs, and one that changed.
const LOOK: u32 = 10;
const LOOK_FOR_ROOFS: u32 = 6;
const LOOK_AGAIN: u32 = 1;
/// How many changed blocks, how many runs of cells that are joined, and how many of a walk's
/// steps cost one unit more.
const BLOCKS_A_UNIT: usize = 64;
const RUNS_A_UNIT: usize = 12;
const STEPS_A_UNIT: usize = 8;
/// What another reach of a section costs.
const REACH: u32 = 2;

/// What's known of a section.
#[derive(Default)]
struct Room {
    /// Its parts; `None` until the walk arrives at it.
    parts: Option<Arc<Parts>>,
    /// Which of them share a way with which of the neighbour's, side by side. Right only where
    /// both were looked at: whoever is looked at last sets both.
    links: [Vec<(u16, u16)>; 6],
    /// The blocks that changed since it was looked at.
    unseen: Mask,
    /// As which of all the last walk or its light came to it; `None` where neither did, so that
    /// no change in it can change what's open.
    arrival: Option<usize>,
    /// Whether its parts are others than in the last walk.
    anew: bool,
    /// Its open cells that the sky's light doesn't fall through.
    roofs: Mask,
    /// The parts the walk reached, and the last one's.
    reached: PartSet,
    before: PartSet,
    /// How the sky's light falls through it, and whether that's otherwise than in the last walk.
    light: Light,
    relit: bool,
    /// Its open cells: those of the parts that were reached, and those with light.
    open: Mask,
}

impl Room {
    fn links_at(&self, side: Side) -> &[(u16, u16)] {
        self.links.get(side as usize).map_or(&[], Vec::as_slice)
    }

    fn link(&mut self, side: Side, links: Vec<(u16, u16)>) {
        if let Some(known) = self.links.get_mut(side as usize) {
            *known = links;
        }
    }
}

/// How far the open space is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Found {
    /// All of it.
    Whole,
    /// Part of it, since then. The rest wasn't looked at yet and counts as closed.
    Part(DateTime<Utc>),
}

/// The open space around a bot.
pub(super) struct Space {
    states: States,
    grid: Option<Grid>,
    /// Every section, and for each chunk whether it's there.
    rooms: Vec<Room>,
    there: Vec<bool>,
    /// For each chunk what closes it above the picture, where the world is higher than that.
    high: Vec<Option<Box<High>>>,
    /// Whether the way leads under the world, and over it. Over it all is open in any case, but
    /// only a way leads in again elsewhere.
    under: bool,
    over: bool,
    /// The cell the bot's feet are in.
    feet: Option<BlockPosition>,
    /// Whether the way may be another one, for more than the changes of `changed`.
    stale: bool,
    /// The sections beside the way in which something changed.
    changed: Vec<usize>,
    /// Since when the walk hasn't come everywhere.
    partly: Option<DateTime<Utc>>,
    /// The sections in which other cells may be seen than before.
    turned: Vec<usize>,
    /// Kept, so that no look needs memory of its own.
    blocks: Blocks,
    nothing: Arc<Parts>,
    all: Arc<Parts>,
}

/// One walk from the bot through the open space.
struct Walk {
    /// What the walk came to and didn't go on from yet.
    next: VecDeque<(usize, u16)>,
    /// What its looks cost, in units of [`Effort`].
    looks: u32,
    /// What noting its reach cost.
    reaches: u32,
    /// How many parts it came to, and to how many sections.
    steps: usize,
    arrivals: usize,
    /// Whether it stopped at a section it had no time to look at.
    missed: bool,
}

impl Walk {
    const fn new() -> Self {
        Self {
            next: VecDeque::new(),
            looks: 0,
            reaches: 0,
            steps: 0,
            arrivals: 0,
            missed: false,
        }
    }

    /// Whether another section may be looked at.
    const fn may_look(&self) -> bool {
        self.looks < WORK_A_LOOK
    }

    /// It comes to a part, if that's one it may still come to.
    fn come_to(&mut self, index: usize, part: u16) {
        if self.steps < MOST_PARTS {
            self.steps += 1;
            self.next.push_back((index, part));
        }
    }
}

impl Space {
    pub(super) fn new() -> Self {
        Self {
            states: States::new(),
            grid: None,
            rooms: Vec::new(),
            there: Vec::new(),
            high: Vec::new(),
            under: false,
            over: false,
            feet: None,
            stale: true,
            changed: Vec::new(),
            partly: None,
            turned: Vec::new(),
            blocks: Blocks::new(),
            nothing: Arc::new(Parts::of(&Mask::None)),
            all: Arc::new(Parts::of(&Mask::All)),
        }
    }

    /// The bot came into another world: nothing known of the last one counts.
    pub(super) fn enter(&mut self) {
        self.grid = None;
        self.rooms.clear();
        self.there.clear();
        self.high.clear();
        self.partly = None;
        self.stale = true;
    }

    /// The block `at` changes.
    pub(super) fn mark_block(&mut self, at: BlockPosition) {
        let place = self.grid.map(|grid| grid.place(SectionPos::holding(at)));
        if let Some(Place::Room(index)) = place
            && let Some(room) = self.rooms.get_mut(index)
            && room.parts.is_some()
        {
            if room.unseen.is_none() && room.arrival.is_some() {
                self.changed.push(index);
            }
            room.unseen.add(Cell::holding(at));
        }
        let above = self
            .grid
            .and_then(|grid| grid.chunk_under(SectionPos::holding(at)));
        if let Some(high) = above.and_then(|chunk| self.high.get_mut(chunk))
            && let Some(known) = high
        {
            if known.mark(at) {
                *high = None;
            }
            self.stale = true;
        }
    }

    /// The chunk `at` came, or came anew.
    pub(super) fn mark_chunk(&mut self, at: ChunkPos) {
        if let Some(chunk) = self.grid.and_then(|grid| grid.chunk(at)) {
            self.forget(chunk);
        }
    }

    /// Forgets what's known of a chunk's sections.
    fn forget(&mut self, chunk: usize) {
        let height = self.grid.map_or(0, |grid| grid.height());
        for room in self.rooms.iter_mut().skip(chunk * height).take(height) {
            room.parts = None;
            room.unseen = Mask::None;
            room.anew = true;
        }
        if let Some(high) = self.high.get_mut(chunk) {
            *high = None;
        }
        self.stale = true;
    }

    /// The sections in which other cells may be seen than when this was asked last.
    pub(super) fn turned(&mut self) -> Vec<SectionPos> {
        let turned = core::mem::take(&mut self.turned);
        let Some(grid) = self.grid else {
            return Vec::new();
        };
        turned
            .into_iter()
            .filter_map(|index| grid.section(index))
            .collect()
    }

    /// Finds the open space around a bot at `position` as it is now, in this area. `None` where
    /// it may be another one than before and there's no `effort` left to look: nothing of it may
    /// be told now.
    pub(super) fn find(
        &mut self,
        now: DateTime<Utc>,
        scene: &impl Scene,
        position: Position,
        grid: (Area, &Dimension),
        effort: &mut Effort,
    ) -> Option<Found> {
        self.show(Grid::new(grid.0, grid.1), scene);
        let feet = block_at(position);
        if self.feet != Some(feet) {
            self.feet = Some(feet);
            self.stale |= !self.is_reached(feet);
        }
        let is_new = self.stale || !self.changed.is_empty();
        if is_new || self.partly.is_some() {
            if effort.may_look(now) {
                self.find_anew(now, scene, feet, effort);
            } else if is_new {
                return None;
            }
        }
        Some(self.partly.map_or(Found::Whole, Found::Part))
    }

    fn find_anew(
        &mut self,
        now: DateTime<Utc>,
        scene: &impl Scene,
        feet: BlockPosition,
        effort: &mut Effort,
    ) {
        let mut walk = Walk::new();
        // In the order the last walk came to them, the bot's own surroundings first: where a
        // server changes more than there's time to look at, those are never what's left out.
        let rooms = &self.rooms;
        let arrival = |index: &usize| rooms.get(*index).and_then(|room| room.arrival);
        self.changed
            .sort_unstable_by_key(|index| Reverse(arrival(index)));
        // Most changes change no way: then nothing needs a walk.
        while !self.stale
            && walk.may_look()
            && let Some(index) = self.changed.pop()
        {
            self.stale = self.look(&mut walk, index, scene);
        }
        if self.stale || self.partly.is_some() || !self.changed.is_empty() {
            self.changed.clear();
            self.walk(&mut walk, feet, scene);
            self.stale = false;
            self.partly = walk.missed.then(|| self.partly.unwrap_or(now));
        }
        effort.spend(walk.looks + walk.reaches + units(walk.steps, STEPS_A_UNIT));
    }

    /// Shows another area: what's known of the sections in both stays.
    fn show(&mut self, grid: Grid, scene: &impl Scene) {
        if self.grid != Some(grid) {
            let before = self.grid.replace(grid);
            let mut rooms = core::mem::take(&mut self.rooms);
            let there = core::mem::take(&mut self.there);
            let mut high = core::mem::take(&mut self.high);
            for chunk in grid.chunks() {
                let known = before.zip(chunk).and_then(|(before, at)| before.chunk(at));
                self.there
                    .push(known.and_then(|known| there.get(known)) == Some(&true));
                let mut high = known.and_then(|known| high.get_mut(known)?.take());
                if let Some(high) = &mut high {
                    high.end_at(grid.area.top());
                }
                self.high.push(high);
                for y in grid.area.heights() {
                    let place = before
                        .zip(chunk)
                        .map(|(before, chunk)| before.place(SectionPos { chunk, y }));
                    let room = match place {
                        Some(Place::Room(index)) => rooms.get_mut(index).map(core::mem::take),
                        _ => None,
                    };
                    self.rooms.push(room.unwrap_or_default());
                }
            }
            self.turned = (0..self.rooms.len()).collect();
            self.stale = true;
        }
        for (index, chunk) in grid.chunks().enumerate() {
            let now = chunk.is_some_and(|at| scene.has_chunk(at));
            if let Some(there) = self.there.get_mut(index)
                && *there != now
            {
                *there = now;
                self.forget(index);
            }
        }
    }

    /// Walks from the bot to everywhere a way leads to, and lets the light fall.
    fn walk(&mut self, walk: &mut Walk, feet: BlockPosition, scene: &impl Scene) {
        for room in &mut self.rooms {
            core::mem::swap(&mut room.before, &mut room.reached);
            room.reached.clear();
            room.arrival = None;
        }
        let under = self.under;
        (self.under, self.over) = (false, false);
        self.begin(walk, feet, scene);
        while let Some((index, part)) = walk.next.pop_front() {
            self.go_on(walk, index, part, scene);
        }
        self.shine(walk, scene);

        for index in 0..self.rooms.len() {
            let Some(room) = self.rooms.get_mut(index) else {
                continue;
            };
            let is_lit_anew = core::mem::take(&mut room.relit);
            let is_anew = core::mem::take(&mut room.anew) || is_lit_anew;
            if !is_anew && room.before == room.reached {
                continue;
            }
            walk.reaches += REACH;
            let parts = room.parts.as_ref();
            let reached = parts.map_or(Mask::None, |parts| parts.cells_of(&room.reached));
            let open = reached.and(&room.light.cells);
            if open != room.open {
                room.open = open;
                self.turn(index);
            }
        }
        if under != self.under {
            self.turned = (0..self.rooms.len()).collect();
        }
    }

    /// Lets the light fall into every chunk from the world's top, the nearest first.
    fn shine(&mut self, walk: &mut Walk, scene: &impl Scene) {
        let Some(grid) = self.grid else {
            return;
        };
        for chunk in grid.nearest() {
            let mut light = if self.there.get(chunk) == Some(&true) {
                self.light_from_above(walk, chunk, scene)
            } else {
                Columns::NONE
            };
            let first = chunk * grid.height();
            for index in (first..first + grid.height()).rev() {
                if !light.is_none() && !self.come_to(walk, index, scene) {
                    light = Columns::NONE;
                }
                let Some(room) = self.rooms.get_mut(index) else {
                    continue;
                };
                if room.anew || room.light.from != light {
                    let open = match &room.parts {
                        Some(parts) if !light.is_none() => parts.mask(),
                        _ => Mask::None,
                    };
                    walk.reaches += u32::from(!light.is_none());
                    let now = Light::falling(light, &open, &room.roofs);
                    room.relit |= now.cells != room.light.cells;
                    room.light = now;
                }
                light = room.light.to;
            }
        }
    }

    /// The columns of a chunk that are open to the sky down to the highest section shown.
    fn light_from_above(&mut self, walk: &mut Walk, chunk: usize, scene: &impl Scene) -> Columns {
        let higher = self.grid.and_then(|grid| Some((grid, grid.higher()?)));
        let Some((grid, top)) = higher else {
            return Columns::ALL;
        };
        let at = grid.section(chunk * grid.height());
        let (Some(at), Some(high)) = (at, self.high.get_mut(chunk)) else {
            return Columns::NONE;
        };
        let high = high.get_or_insert_with(|| Box::new(High::new(top)));
        while !high.is_known(grid.area.top()) {
            // Where there's no time left to look at all of it, none of it counts.
            if !walk.may_look() {
                walk.missed = true;
                return Columns::NONE;
            }
            let states = &mut self.states;
            if let Some(looks) = high.look(|at| states.is_clear(scene.block(at), scene)) {
                walk.looks += LOOK_AGAIN + units(looks, BLOCKS_A_UNIT);
            } else if let Some(y) = high.next(grid.area.top()) {
                walk.looks += LOOK;
                self.blocks.fill(Block::Missing);
                scene.section(SectionPos { y, ..at }, &mut self.blocks);
                high.take(&self.blocks.open(|block| states.is_clear(block, scene)));
            }
        }
        high.light()
    }

    /// Notes that in this section and the ones beside it other cells may be seen.
    fn turn(&mut self, index: usize) {
        let Some(grid) = self.grid else {
            return;
        };
        self.turned.push(index);
        for side in Side::ALL {
            if let Place::Room(other) = grid.beside(index, side) {
                self.turned.push(other);
            }
        }
    }

    /// The walk's first step: the cell the bot's feet are in. Where that's closed, as soul sand
    /// is for who stands on it, the one above.
    fn begin(&mut self, walk: &mut Walk, feet: BlockPosition, scene: &impl Scene) {
        for at in [feet, above(feet)] {
            let place = self.grid.map(|grid| grid.place(SectionPos::holding(at)));
            match place {
                Some(Place::Under) => return self.leave(walk, Side::Down, scene),
                Some(Place::Over) => return self.leave(walk, Side::Up, scene),
                Some(Place::Room(index)) if self.come_to(walk, index, scene) => {
                    let Some(room) = self.rooms.get_mut(index) else {
                        return;
                    };
                    let parts = room.parts.as_ref();
                    if let Some(part) = parts.and_then(|parts| parts.at(Cell::holding(at))) {
                        room.reached.add(part);
                        walk.come_to(index, part);
                        return;
                    }
                }
                _ => {}
            }
            // Of one it couldn't look at it isn't known whether it's closed.
            if walk.missed {
                return;
            }
        }
    }

    /// Goes on from a part to those beside it.
    fn go_on(&mut self, walk: &mut Walk, index: usize, part: u16, scene: &impl Scene) {
        let Some(grid) = self.grid else {
            return;
        };
        for side in Side::ALL {
            let parts = self.rooms.get(index).and_then(|room| room.parts.as_ref());
            if !parts.is_some_and(|parts| parts.touches(part, side)) {
                continue;
            }
            match grid.beside(index, side) {
                Place::Nowhere => {}
                Place::Under | Place::Over => self.leave(walk, side, scene),
                Place::Room(other) => {
                    if !self.come_to(walk, other, scene) {
                        continue;
                    }
                    let both = self.rooms.get_disjoint_mut([index, other]);
                    let Ok([own, beside]) = both else {
                        continue;
                    };
                    let links = own.links_at(side);
                    let first = links.partition_point(|(own, _)| *own < part);
                    let links = links.iter().skip(first);
                    for (_, link) in links.take_while(|(own, _)| *own == part) {
                        if beside.reached.add(*link) {
                            walk.come_to(other, *link);
                        }
                    }
                }
            }
        }
    }

    /// The way leads out of the world at its lowest or its highest block. Nothing closes the
    /// room there, so it leads in again wherever that end is open.
    fn leave(&mut self, walk: &mut Walk, side: Side, scene: &impl Scene) {
        let out = if side == Side::Up {
            &mut self.over
        } else {
            &mut self.under
        };
        if core::mem::replace(out, true) {
            return;
        }
        let height = self.grid.map_or(1, |grid| grid.height());
        let end = if side == Side::Up { height - 1 } else { 0 };
        for index in (end..self.rooms.len()).step_by(height) {
            if !self.come_to(walk, index, scene) {
                continue;
            }
            if let Some(room) = self.rooms.get_mut(index)
                && let Some(parts) = &room.parts
            {
                for part in parts.touching(side) {
                    if room.reached.add(part) {
                        walk.come_to(index, part);
                    }
                }
            }
        }
    }

    /// The walk arrives at a section: whether its parts are known as they are now.
    fn come_to(&mut self, walk: &mut Walk, index: usize, scene: &impl Scene) -> bool {
        let chunk = index / self.grid.map_or(1, |grid| grid.height());
        let Some(room) = self.rooms.get_mut(index) else {
            return false;
        };
        if self.there.get(chunk) != Some(&true) {
            return false;
        }
        if room.arrival.is_none() {
            room.arrival = Some(walk.arrivals);
            walk.arrivals += 1;
        }
        if room.parts.is_some() && room.unseen.is_none() {
            return true;
        }
        if !walk.may_look() {
            walk.missed = true;
            return false;
        }
        self.look(walk, index, scene);
        true
    }

    /// Looks at a section's blocks, or at those that changed. Returns whether what's open there
    /// is something else now.
    fn look(&mut self, walk: &mut Walk, index: usize, scene: &impl Scene) -> bool {
        let Some((open, roofs)) = self.read(walk, index, scene) else {
            return false;
        };
        let parts = match &open {
            Mask::None => Arc::clone(&self.nothing),
            Mask::All => Arc::clone(&self.all),
            Mask::Some(_) => {
                let parts = Parts::of(&open);
                walk.looks += units(parts.runs(), RUNS_A_UNIT);
                Arc::new(parts)
            }
        };
        let Some(room) = self.rooms.get_mut(index) else {
            return false;
        };
        let (has_other_roofs, has_other_parts) =
            (room.roofs != roofs, room.parts.as_ref() != Some(&parts));
        room.roofs = roofs;
        if has_other_parts {
            room.parts = Some(parts);
            self.link(index);
        }
        let is_other = has_other_parts || has_other_roofs;
        if is_other && let Some(room) = self.rooms.get_mut(index) {
            room.anew = true;
        }
        is_other
    }

    /// A section's open cells, and which of them are roofs; `None` where both are as they were.
    fn read(&mut self, walk: &mut Walk, index: usize, scene: &impl Scene) -> Option<(Mask, Mask)> {
        let at = self.grid?.section(index)?;
        let (room, states) = (self.rooms.get_mut(index)?, &mut self.states);
        let unseen = core::mem::take(&mut room.unseen);
        if let Some(parts) = &room.parts
            && let Mask::Some(cells) = unseen
            && cells.count() < WHOLE_SECTION
        {
            let (mut open, mut roofs) = (None, None);
            let mut count = 0;
            for cell in cells.cells() {
                count += 1;
                let block = scene.block(at.block(cell));
                let is_open = states.is_open(block, scene);
                if parts.at(cell).is_some() != is_open {
                    let open = open.get_or_insert_with(|| parts.open());
                    open.set(cell, is_open);
                }
                let is_roof = is_open && !states.is_clear(block, scene);
                if room.roofs.has(cell) != is_roof {
                    let roofs = roofs.get_or_insert_with(|| room.roofs.bits());
                    roofs.set(cell, is_roof);
                }
            }
            walk.looks += LOOK_AGAIN + units(count, BLOCKS_A_UNIT);
            if open.is_none() && roofs.is_none() {
                return None;
            }
            let open = open.unwrap_or_else(|| parts.open());
            let roofs = roofs.map_or_else(|| room.roofs.clone(), Mask::of);
            return Some((Mask::of(open), roofs));
        }
        walk.looks += LOOK;
        self.blocks.fill(Block::Missing);
        scene.section(at, &mut self.blocks);
        let mut has_roofs = false;
        let open = self.blocks.open(|block| {
            let is_open = states.is_open(block, scene);
            has_roofs |= is_open && !states.is_clear(block, scene);
            is_open
        });
        if !has_roofs {
            return Some((open, Mask::None));
        }
        walk.looks += LOOK_FOR_ROOFS;
        let is_roof = |block| states.is_open(block, scene) && !states.is_clear(block, scene);
        Some((open, self.blocks.open(is_roof)))
    }

    /// Finds which parts of a section share a way with which of the ones beside it.
    fn link(&mut self, index: usize) {
        let parts = |rooms: &[Room], index: usize| rooms.get(index)?.parts.clone();
        let (Some(grid), Some(own)) = (self.grid, parts(&self.rooms, index)) else {
            return;
        };
        for side in Side::ALL {
            let Place::Room(other) = grid.beside(index, side) else {
                continue;
            };
            let Some(beside) = parts(&self.rooms, other) else {
                continue;
            };
            let all = Arc::ptr_eq(&own, &self.all) && Arc::ptr_eq(&beside, &self.all);
            let links = if all {
                vec![(0, 0)]
            } else {
                own.links(side, &beside)
            };
            let mut back: Vec<_> = links.iter().map(|(one, two)| (*two, *one)).collect();
            back.sort_unstable();
            for (index, side, links) in [(index, side, links), (other, side.opposite(), back)] {
                if let Some(room) = self.rooms.get_mut(index) {
                    room.link(side, links);
                }
            }
        }
    }

    /// Whether the last walk came to the cell `at`.
    fn is_reached(&self, at: BlockPosition) -> bool {
        match self.grid.map(|grid| grid.place(SectionPos::holding(at))) {
            Some(Place::Room(index)) => self.rooms.get(index).is_some_and(|room| {
                let part = room
                    .parts
                    .as_ref()
                    .and_then(|parts| parts.at(Cell::holding(at)));
                part.is_some_and(|part| room.reached.has(part))
            }),
            Some(Place::Under) => self.under,
            Some(Place::Over) => self.over,
            Some(Place::Nowhere) | None => false,
        }
    }

    /// Whether the cell `at` is in the open space.
    fn is_open(&self, at: BlockPosition) -> bool {
        match self.grid.map(|grid| grid.place(SectionPos::holding(at))) {
            Some(Place::Room(index)) => {
                let room = self.rooms.get(index);
                room.is_some_and(|room| room.open.has(Cell::holding(at)))
            }
            Some(Place::Under) => self.under,
            Some(Place::Over) => true,
            Some(Place::Nowhere) | None => false,
        }
    }

    /// Every section of the picture with the square of the distance from `from` to the nearest
    /// of its blocks, the nearest first.
    pub(super) fn sections(&self, from: Position) -> Vec<(f64, SectionPos)> {
        let sections = self.grid.into_iter().flat_map(|grid| {
            let rooms = 0..self.rooms.len();
            rooms.filter_map(move |index| grid.section(index))
        });
        let mut sections: Vec<_> = sections.map(|at| (at.square_to(from), at)).collect();
        sections.sort_unstable_by(|(one, a), (other, b)| one.total_cmp(other).then(a.cmp(b)));
        sections
    }

    /// The chunks of the picture, the nearest first.
    pub(super) fn chunks(&self) -> impl Iterator<Item = ChunkPos> {
        self.grid.into_iter().flat_map(|grid| {
            let chunks = grid.nearest().into_iter();
            chunks.filter_map(move |chunk| Some(grid.section(chunk * grid.height())?.chunk))
        })
    }

    /// The cells of the section `at` that are in the open space or beside it.
    pub(super) fn seen(&self, at: SectionPos) -> Mask {
        /// The cells at x 0 of a word's four rows.
        const FIRST: u64 = 0x0001_0001_0001_0001;
        let (Some(grid), Some(Place::Room(index))) =
            (self.grid, self.grid.map(|grid| grid.place(at)))
        else {
            return Mask::None;
        };
        let open = |place: Place| match place {
            Place::Room(index) => self.rooms.get(index).map_or(&Mask::None, |room| &room.open),
            Place::Under if self.under => &Mask::All,
            Place::Over => &Mask::All,
            _ => &Mask::None,
        };
        let own = open(Place::Room(index));
        let [west, east, north, south, down, up] =
            Side::ALL.map(|side| open(grid.beside(index, side)));
        if *own == Mask::All {
            return Mask::All;
        }
        if [own, west, east, north, south, down, up]
            .iter()
            .all(|mask| mask.is_none())
        {
            return Mask::None;
        }
        Mask::from_words(|index| {
            let word = own.word(index);
            let (row, layer) = (index % 4, index / 4);
            let (north, south) = (
                if row == 0 {
                    north.word(index + 3)
                } else {
                    own.word(index - 1)
                },
                if row == 3 {
                    south.word(index - 3)
                } else {
                    own.word(index + 1)
                },
            );
            let (down, up) = (
                if layer == 0 {
                    down.word(index + 60)
                } else {
                    own.word(index - 4)
                },
                if layer == 15 {
                    up.word(index - 60)
                } else {
                    own.word(index + 4)
                },
            );
            word | (word << 1 & !FIRST)
                | (word >> 1 & !(FIRST << 15))
                | (west.word(index) >> 15 & FIRST)
                | (east.word(index) & FIRST) << 15
                | word << 16
                | word >> 16
                | north >> 48
                | south << 48
                | down
                | up
        })
    }

    /// Whether the block `at` is in the open space or beside it.
    pub(super) fn sees(&self, at: BlockPosition) -> bool {
        let steps = [
            (0, 0, 0),
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ];
        let shown = self.grid.map(|grid| grid.place(SectionPos::holding(at)));
        matches!(shown, Some(Place::Room(_)))
            && steps.iter().any(|(x, y, z)| {
                self.is_open(BlockPosition {
                    x: at.x.saturating_add(*x),
                    y: at.y.saturating_add(*y),
                    z: at.z.saturating_add(*z),
                })
            })
    }

    /// Whether the block `at` was in the open space or beside it when that was last looked for,
    /// its chunk was there then, and hasn't come anew since.
    pub(super) fn saw(&self, at: BlockPosition) -> bool {
        let section = SectionPos::holding(at);
        let Some(grid) = self.grid else {
            return false;
        };
        let chunk = grid.chunk(section.chunk);
        let was_there = chunk.and_then(|chunk| self.there.get(chunk)) == Some(&true);
        let Place::Room(index) = grid.place(section) else {
            return false;
        };
        let is_old = self.rooms.get(index).is_some_and(|room| !room.anew);
        was_there && is_old && self.sees(at)
    }

    pub(super) fn holds_entity(&self, entity: &Entity) -> bool {
        let [_, height] = entity.size();
        self.holds(&entity.spot(), height)
    }

    /// Whether who stands at `spot`, `height` parts of a block high, is in the open space: with
    /// its feet, or with what's above them, as on soul sand.
    pub(super) fn holds(&self, spot: &Spot, height: u16) -> bool {
        let [x, y, z] = spot.at;
        let top = y
            .saturating_add(i32::from(height).max(1) - 1)
            .div_euclid(Spot::PARTS);
        let [x, y, z] = [x, y, z].map(|part| part.div_euclid(Spot::PARTS));
        (y..=top.min(y + MOST_ABOVE)).any(|y| self.is_open(BlockPosition { x, y, z }))
    }
}

/// What `things` cost, so many of them a unit.
fn units(things: usize, a_unit: usize) -> u32 {
    u32::try_from(things / a_unit).unwrap_or(u32::MAX)
}

/// How many blocks above an entity's feet are asked for: a ghast's height.
const MOST_ABOVE: i32 = 3;

const fn above(at: BlockPosition) -> BlockPosition {
    BlockPosition {
        y: at.y.saturating_add(1),
        ..at
    }
}
