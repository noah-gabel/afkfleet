//! From a list of block states to a pack: which files each needs, read once
//! and shared, and what becomes of one that can't be drawn.
//!
//! **A state stands alone:** what's wrong with one, or is too much, makes
//! that one an outline and leaves the others as they are.

use std::collections::HashMap;
use std::rc::Rc;

use crate::bake::{Face, bake};
use crate::blocks::{self, Fluid, Tint};
use crate::blockstate::{Blockstate, Part};
use crate::colour;
use crate::limits::Limits;
use crate::model::{Chain, Model};
use crate::name::StateName;
use crate::pack::{Block, Drawn, Look, Pack, Parts, Pictures, State, TooManyStates};
use crate::picture::{Blend, Picture};
use crate::zip::{Fault, Files};

/// How `states` look, from a jar's files or without any.
pub(crate) fn pack<S: AsRef<str>>(
    files: Option<&Files>,
    states: &[S],
    limits: &Limits,
) -> Result<Pack, TooManyStates> {
    if states.len() > limits.states {
        return Err(TooManyStates);
    }
    let mut parts = Parts::default();
    let mut blocks: HashMap<&str, Block> = HashMap::new();
    let mut groups = 0_u16;
    let mut reading = files.map(|files| Reading::new(files, limits));
    let (mut water, mut lava) = (None, None);
    for name in states {
        let Some(name) = StateName::parse(name.as_ref(), limits.state_name) else {
            parts.add_state(State {
                look: Look::NoName,
                drawn: Drawn::default(),
                block: Block::of("", &mut groups),
                fluid: None,
            });
            continue;
        };
        let fluid = blocks::fluid(&name);
        let (look, drawn) = if blocks::is_unseen(name.block) || blocks::is_fluid(name.block) {
            (Look::Nothing, Drawn::default())
        } else {
            match &mut reading {
                Some(reading) => reading.look(&name, &mut parts),
                None => (Look::NoJar, Drawn::default()),
            }
        };
        if let (Some(reading), Some((fluid, _))) = (&mut reading, fluid) {
            let (picture, file) = match fluid {
                Fluid::Water => (&mut water, "block/water_still"),
                Fluid::Lava => (&mut lava, "block/lava_still"),
            };
            *picture = reading.pictures.number(file, &mut reading.source).ok();
        }
        let block = blocks
            .entry(name.block)
            .or_insert_with(|| Block::of(name.block, &mut groups));
        parts.add_state(State {
            look,
            drawn,
            block: *block,
            fluid,
        });
    }
    let pictures = Pictures {
        pixels: reading.map_or_else(Vec::new, |reading| reading.pictures.pixels),
        water: water.map(|(number, _)| number),
        lava: lava.map(|(number, _)| number),
    };
    parts.pack(&pictures).ok_or(TooManyStates)
}

impl Block {
    /// What's the same for every state of a block. `groups` counts the groups
    /// there are.
    fn of(name: &str, groups: &mut u16) -> Self {
        // Past the last number there's no further group: sides are drawn that needn't be.
        let group = match groups.checked_add(1) {
            Some(next) if blocks::hides_its_own(name) => {
                *groups = next;
                next
            }
            _ => 0,
        };
        Self {
            colour: colour::of(name),
            see_through: blocks::is_see_through(name),
            group,
        }
    }
}

/// Where files come from, and how much of them may still be inflated.
struct Source<'a> {
    files: &'a Files,
    limits: &'a Limits,
    left: usize,
}

impl Source<'_> {
    fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>, Fault> {
        self.files.content(name, &mut self.left)
    }
}

/// A picture's number in the pack, and how it's drawn.
type Numbered = (u16, Blend);

/// The pack's pictures so far, numbered as they're first needed.
#[derive(Default)]
struct Gallery {
    pixels: Vec<u8>,
    known: HashMap<String, Result<Numbered, Fault>>,
    count: u16,
}

impl Gallery {
    fn number(&mut self, name: &str, source: &mut Source<'_>) -> Result<Numbered, Fault> {
        if let Some(known) = self.known.get(name) {
            return *known;
        }
        let numbered = self.add(name, source);
        self.known.insert(name.to_owned(), numbered);
        numbered
    }

    fn add(&mut self, name: &str, source: &mut Source<'_>) -> Result<Numbered, Fault> {
        if usize::from(self.count) >= source.limits.pictures {
            return Err(Fault::OverABound);
        }
        let file = source.read(&format!("textures/{name}.png"))?;
        let picture = Picture::decode(&file.ok_or(Fault::Unreadable)?, source.limits)?;
        let number = self.count;
        self.count = number.checked_add(1).ok_or(Fault::OverABound)?;
        self.pixels.extend(picture.pixels);
        Ok((number, picture.blend))
    }
}

/// The models a state is put together from, by their number in
/// [`Reading::baked`], and the tint: what looks the same is written once.
type Shared = (Vec<usize>, Tint);

/// A jar's files as they're read for one pack: each at most once.
struct Reading<'a> {
    source: Source<'a>,
    pictures: Gallery,
    blocks: HashMap<String, Result<Option<Rc<Blockstate>>, Fault>>,
    models: HashMap<String, Result<Rc<Model>, Fault>>,
    baked: Vec<Vec<Face>>,
    numbers: HashMap<Part, Result<usize, Fault>>,
    /// All faces in `baked`.
    made: usize,
    shared: HashMap<Shared, Drawn>,
}

impl<'a> Reading<'a> {
    fn new(files: &'a Files, limits: &'a Limits) -> Self {
        Self {
            source: Source {
                files,
                limits,
                left: limits.inflated,
            },
            pictures: Gallery::default(),
            blocks: HashMap::new(),
            models: HashMap::new(),
            baked: Vec::new(),
            numbers: HashMap::new(),
            made: 0,
            shared: HashMap::new(),
        }
    }

    /// How a state is drawn, its faces written to `parts`.
    fn look(&mut self, state: &StateName<'_>, parts: &mut Parts) -> (Look, Drawn) {
        match self.draw(state, parts) {
            Ok(Some(drawn)) if drawn.count > 0 => (Look::Faces, drawn),
            Ok(Some(_)) => (Look::NoShape, Drawn::default()),
            Ok(None) => (Look::Unknown, Drawn::default()),
            Err(Fault::Unreadable) => (Look::Unreadable, Drawn::default()),
            Err(Fault::OverABound) => (Look::OverABound, Drawn::default()),
        }
    }

    /// `None` if the jar doesn't know the state.
    fn draw(&mut self, state: &StateName<'_>, parts: &mut Parts) -> Result<Option<Drawn>, Fault> {
        let Some(block) = self.block(state.block)? else {
            return Ok(None);
        };
        let Some(models) = block.parts(state) else {
            return Ok(None);
        };
        if models.len() > self.source.limits.parts {
            return Err(Fault::OverABound);
        }
        let numbers = models
            .into_iter()
            .map(|part| self.number(part))
            .collect::<Result<Vec<_>, _>>()?;
        let shared = (numbers, blocks::tint(state.block));
        if let Some(drawn) = self.shared.get(&shared) {
            return Ok(Some(*drawn));
        }
        let faces: Vec<_> = shared
            .0
            .iter()
            .filter_map(|number| self.baked.get(*number))
            .flatten()
            .collect();
        if parts.faces() + faces.len() > self.source.limits.faces {
            return Err(Fault::OverABound);
        }
        let drawn = drawn(&faces, parts.faces()).ok_or(Fault::OverABound)?;
        for face in faces {
            parts.add_face(face, shared.1);
        }
        self.shared.insert(shared, drawn);
        Ok(Some(drawn))
    }

    fn block(&mut self, name: &str) -> Result<Option<Rc<Blockstate>>, Fault> {
        if let Some(known) = self.blocks.get(name) {
            return known.clone();
        }
        let block = self
            .source
            .read(&format!("blockstates/{name}.json"))
            .and_then(|file| {
                file.map(|json| Blockstate::read(&json, self.source.limits).map(Rc::new))
                    .transpose()
            });
        self.blocks.insert(name.to_owned(), block.clone());
        block
    }

    /// The number of a turned model's faces.
    fn number(&mut self, part: &Part) -> Result<usize, Fault> {
        if let Some(known) = self.numbers.get(part) {
            return *known;
        }
        let number = self.bake(part);
        self.numbers.insert(part.clone(), number);
        number
    }

    fn bake(&mut self, part: &Part) -> Result<usize, Fault> {
        // The last model that's let in may pass the bound by its own few faces.
        if self.made >= self.source.limits.faces {
            return Err(Fault::OverABound);
        }
        let chain = self.chain(&part.model)?;
        let (source, pictures) = (&mut self.source, &mut self.pictures);
        let limits = source.limits;
        let faces = bake(&chain, part.turn, part.lock, limits, |name| {
            pictures.number(name, source)
        })?;
        self.made += faces.len();
        self.baked.push(faces);
        Ok(self.baked.len() - 1)
    }

    /// A model and its parents.
    fn chain(&mut self, name: &str) -> Result<Chain, Fault> {
        let mut chain = vec![self.model(name)?];
        while let Some(parent) = chain.last().and_then(|model| model.parent.clone()) {
            if chain.len() >= self.source.limits.chain {
                return Err(Fault::OverABound);
            }
            chain.push(self.model(&parent)?);
        }
        Ok(Chain(chain))
    }

    fn model(&mut self, name: &str) -> Result<Rc<Model>, Fault> {
        if let Some(known) = self.models.get(name) {
            return known.clone();
        }
        let file = self.source.read(&format!("models/{name}.json"));
        let model = file.and_then(|file| {
            Model::read(&file.ok_or(Fault::Unreadable)?, self.source.limits).map(Rc::new)
        });
        self.models.insert(name.to_owned(), model.clone());
        model
    }
}

/// What a state's faces, which begin at the number `first`, say about it.
/// `None` if there are more than a state may have.
fn drawn(faces: &[&Face], first: usize) -> Option<Drawn> {
    let hides = faces
        .iter()
        .filter(|face| face.blend == Blend::Opaque)
        .filter_map(|face| face.covers())
        .fold(0, |hides, side| hides | side.bit());
    Some(Drawn {
        first: u32::try_from(first).ok()?,
        count: u16::try_from(faces.len()).ok()?,
        hides,
    })
}
