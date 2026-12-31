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
    states: HashMap<StateId, Code>,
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
                    self.states.insert(*state, code);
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

    /// Forgets all but the first `count`: the message that told the others never went out.
    pub(super) fn truncate(&mut self, count: usize) {
        for key in self.order.drain(count.min(self.order.len())..) {
            match key {
                Key::State(state) => self.states.remove(&state),
                Key::Kind(kind) => self.kinds.remove(&kind),
            };
        }
    }
}

/// The codes for one message, and the names it needs that weren't told yet. If there are any,
/// they're told first and the message is made anew.
pub(super) struct Naming<'a> {
    names: &'a Names,
    wanted: Vec<Key>,
    known: HashSet<Key>,
}

impl<'a> Naming<'a> {
    pub(super) fn new(names: &'a Names) -> Self {
        Self {
            names,
            wanted: Vec::new(),
            known: HashSet::new(),
        }
    }

    pub(super) fn block(&mut self, block: Block) -> Code {
        match block {
            Block::Missing => Code::MISSING,
            Block::Air => Code::AIR,
            Block::State(state) => match self.names.states.get(&state) {
                Some(code) => *code,
                None => self.want(Key::State(state)),
            },
        }
    }

    pub(super) fn kind(&mut self, kind: &Identifier) -> Code {
        match self.names.kinds.get(kind) {
            Some(code) => *code,
            None => self.want(Key::Kind(kind.clone())),
        }
    }

    /// Asks for a name while the picture has room for one. The code it returns is right only
    /// where there's none: otherwise this message isn't sent.
    fn want(&mut self, key: Key) -> Code {
        let room = self.names.len() + self.wanted.len() < MAX_NAMES;
        if room && !self.is_full() && self.known.insert(key.clone()) {
            self.wanted.push(key);
        }
        Code::MISSING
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
