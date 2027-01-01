//! Which names a picture was told, and which a message needs first.

use std::collections::{HashMap, HashSet};

use super::super::caps::{MAX_NAMES, MAX_NAMES_A_MESSAGE};
use super::super::name::{Code, Name};
use super::super::section::{Block, StateId};
use super::Scene;
use crate::script::Identifier;

/// What a name stands for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Key {
    State(StateId),
    Kind(Identifier),
}

/// The names a picture was told, in order: a name's place says its [`Code`].
#[derive(Default)]
pub(super) struct Names {
    /// Each state's code, by the state's own number: looked up for every block that's told.
    /// [`Code::MISSING`] where it has none.
    states: Vec<Code>,
    kinds: HashMap<Identifier, Code>,
    order: Vec<Key>,
}

impl Names {
    pub(super) const fn len(&self) -> usize {
        self.order.len()
    }

    /// Adds `wanted` and returns the names to tell.
    pub(super) fn add(&mut self, wanted: Vec<Key>, scene: &impl Scene) -> Vec<Name> {
        let mut names = Vec::with_capacity(wanted.len());
        for key in wanted {
            let Some(code) = Code::of_name(self.order.len()) else {
                break;
            };
            names.push(match &key {
                Key::State(state) => {
                    self.set(*state, code);
                    scene.name(*state).unwrap_or_else(Name::unknown)
                }
                Key::Kind(kind) => {
                    self.kinds.insert(kind.clone(), code);
                    Name::of_kind(kind)
                }
            });
            self.order.push(key);
        }
        names
    }

    fn state(&self, StateId(number): StateId) -> Option<Code> {
        let code = self.states.get(usize::from(number)).copied();
        code.filter(|code| *code != Code::MISSING)
    }

    fn set(&mut self, StateId(number): StateId, code: Code) {
        let index = usize::from(number);
        if self.states.len() <= index {
            self.states.resize(index + 1, Code::MISSING);
        }
        if let Some(known) = self.states.get_mut(index) {
            *known = code;
        }
    }

    /// Forgets all but the first `count`: the message that told the others never went out.
    pub(super) fn truncate(&mut self, count: usize) {
        for key in self.order.drain(count.min(self.order.len())..) {
            match key {
                Key::State(StateId(number)) => {
                    if let Some(code) = self.states.get_mut(usize::from(number)) {
                        *code = Code::MISSING;
                    }
                }
                Key::Kind(kind) => {
                    self.kinds.remove(&kind);
                }
            }
        }
    }
}

/// The codes for one message, and the names it needs that weren't told yet. If there are any,
/// they're told first and the message is made anew.
pub(super) struct Naming<'a> {
    names: &'a Names,
    wanted: Vec<Key>,
    /// Which of them are wanted already: a bit for each state's number, and the kinds.
    states: Vec<u64>,
    kinds: HashSet<Identifier>,
    /// How many different blocks in a row it was asked for: what the message costs to make.
    asked: usize,
}

impl<'a> Naming<'a> {
    pub(super) fn new(names: &'a Names) -> Self {
        Self {
            names,
            wanted: Vec::new(),
            states: Vec::new(),
            kinds: HashSet::new(),
            asked: 0,
        }
    }

    pub(super) fn block(&mut self, block: Block) -> Code {
        self.asked += 1;
        match block {
            Block::Missing => Code::MISSING,
            Block::Air => Code::AIR,
            Block::State(state) => self.names.state(state).unwrap_or_else(|| {
                if self.has_room() && self.is_new(state) {
                    self.wanted.push(Key::State(state));
                }
                Code::MISSING
            }),
        }
    }

    pub(super) fn kind(&mut self, kind: &Identifier) -> Code {
        if let Some(code) = self.names.kinds.get(kind) {
            return *code;
        }
        if self.has_room() && self.kinds.insert(kind.clone()) {
            self.wanted.push(Key::Kind(kind.clone()));
        }
        Code::MISSING
    }

    /// Whether the picture and the message have room for another name. Where the picture has
    /// none, the thing is missing; where the message has none, it isn't sent, but the names.
    const fn has_room(&self) -> bool {
        self.names.len() + self.wanted.len() < MAX_NAMES && !self.is_full()
    }

    /// Whether the state wasn't wanted until now.
    fn is_new(&mut self, StateId(number): StateId) -> bool {
        let (index, bit) = (usize::from(number / 64), 1 << (number % 64));
        if self.states.len() <= index {
            self.states.resize(index + 1, 0);
        }
        self.states.get_mut(index).is_some_and(|known| {
            let new = *known & bit == 0;
            *known |= bit;
            new
        })
    }

    /// How many different blocks in a row it was asked for.
    pub(super) const fn asked(&self) -> usize {
        self.asked
    }

    /// Whether as many names are wanted as one message holds: looking on brings no more.
    pub(super) const fn is_full(&self) -> bool {
        self.wanted.len() >= MAX_NAMES_A_MESSAGE
    }

    /// The names to tell first.
    pub(super) fn wanted(self) -> Vec<Key> {
        self.wanted
    }
}
