//! Which names a picture was told, and which a message needs first.

use std::collections::HashMap;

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
                    set_code(&mut self.states, *state, code);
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

    fn state(&self, state: StateId) -> Option<Code> {
        code_of(&self.states, state)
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

/// A state's code among those by their states' numbers.
fn code_of(codes: &[Code], StateId(number): StateId) -> Option<Code> {
    let code = codes.get(usize::from(number)).copied();
    code.filter(|code| *code != Code::MISSING)
}

fn set_code(codes: &mut Vec<Code>, StateId(number): StateId, code: Code) {
    let index = usize::from(number);
    if codes.len() <= index {
        codes.resize(index + 1, Code::MISSING);
    }
    if let Some(known) = codes.get_mut(index) {
        *known = code;
    }
}

/// The codes for one message, and the names it needs that weren't told yet. If there are any,
/// they're told first, in this order: so a code can be given before its name is told.
pub(super) struct Naming<'a> {
    names: &'a Names,
    wanted: Vec<Key>,
    /// The codes they'll have: each state's by its number, as [`Names`] has them, and the kinds'.
    states: Vec<Code>,
    kinds: HashMap<Identifier, Code>,
    /// How many different blocks in a row it was asked for: what the message costs to make.
    asked: usize,
}

impl<'a> Naming<'a> {
    pub(super) fn new(names: &'a Names) -> Self {
        Self {
            names,
            wanted: Vec::new(),
            states: Vec::new(),
            kinds: HashMap::new(),
            asked: 0,
        }
    }

    pub(super) fn block(&mut self, block: Block) -> Code {
        self.asked += 1;
        match block {
            Block::Missing => Code::MISSING,
            Block::Air => Code::AIR,
            Block::State(state) => {
                let known = self.names.state(state);
                known
                    .or_else(|| code_of(&self.states, state))
                    .unwrap_or_else(|| {
                        let code = self.want(Key::State(state));
                        if code != Code::MISSING {
                            set_code(&mut self.states, state, code);
                        }
                        code
                    })
            }
        }
    }

    pub(super) fn kind(&mut self, kind: &Identifier) -> Code {
        if let Some(code) = (self.names.kinds.get(kind)).or_else(|| self.kinds.get(kind)) {
            return *code;
        }
        let code = self.want(Key::Kind(kind.clone()));
        if code != Code::MISSING {
            self.kinds.insert(kind.clone(), code);
        }
        code
    }

    /// The code `key` has once its name is told. [`Code::MISSING`] where the picture has no room
    /// for another name, and then the thing is missing; or where the message of names has none,
    /// and then this one isn't sent ([`is_full`](Self::is_full)).
    fn want(&mut self, key: Key) -> Code {
        let place = self.names.len() + self.wanted.len();
        if place >= MAX_NAMES || self.is_full() {
            return Code::MISSING;
        }
        let code = Code::of_name(place).unwrap_or(Code::MISSING);
        self.wanted.push(key);
        code
    }

    /// How many different blocks in a row it was asked for.
    pub(super) const fn asked(&self) -> usize {
        self.asked
    }

    /// Whether as many names are wanted as one message holds: looking on brings no more, and the
    /// message may lack some.
    pub(super) const fn is_full(&self) -> bool {
        self.wanted.len() >= MAX_NAMES_A_MESSAGE
    }

    /// The names to tell first.
    pub(super) fn wanted(self) -> Vec<Key> {
        self.wanted
    }
}
