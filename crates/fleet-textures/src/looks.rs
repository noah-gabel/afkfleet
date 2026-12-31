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
pub(crate) fn pack<'a, S: AsRef<str>>(
    files: Option<&'a Files>,
    states: &'a [S],
    limits: &'a Limits,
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
        let Some(name) = StateName::parse(name.as_ref(), limits) else {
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

/// Where files come from, and how much one pack may still take of them.
struct Source<'a> {
    files: &'a Files,
    limits: &'a Limits,
    /// How much may still be inflated, of files and of the pictures in them.
    left: usize,
    /// How much memory what's parsed and kept may still take.
    room: usize,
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
        let file = file.ok_or(Fault::Unreadable)?;
        let picture = Picture::decode(&file, source.limits, &mut source.left)?;
        let number = self.count;
        self.count = number.checked_add(1).ok_or(Fault::OverABound)?;
        self.pixels.extend(picture.pixels);
        Ok((number, picture.blend))
    }
}

/// A turned model's number in [`Reading::baked`].
type Turned = u16;

/// The models a state is put together from, and the tint: what looks the
/// same is written once.
type Shared = (Box<[Turned]>, Tint);

/// A jar's files as they're read for one pack: each at most once.
struct Reading<'a> {
    source: Source<'a>,
    pictures: Gallery,
    blocks: HashMap<&'a str, Result<Option<Rc<Blockstate>>, Fault>>,
    models: HashMap<Box<str>, Result<Rc<Model>, Fault>>,
    baked: Vec<Vec<Face>>,
    numbers: HashMap<Part, Result<Turned, Fault>>,
    /// The faces of all models in `baked`, and of those that began to be
    /// turned and couldn't be drawn.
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
                room: limits.kept,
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
    fn look(&mut self, state: &StateName<'a>, parts: &mut Parts) -> (Look, Drawn) {
        match self.draw(state, parts) {
            Ok(Some(drawn)) if drawn.count > 0 => (Look::Faces, drawn),
            Ok(Some(_)) => (Look::NoShape, Drawn::default()),
            Ok(None) => (Look::Unknown, Drawn::default()),
            Err(Fault::Unreadable) => (Look::Unreadable, Drawn::default()),
            Err(Fault::OverABound) => (Look::OverABound, Drawn::default()),
        }
    }

    /// `None` if the jar doesn't know the state.
    fn draw(&mut self, state: &StateName<'a>, parts: &mut Parts) -> Result<Option<Drawn>, Fault> {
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
            .collect::<Result<_, _>>()?;
        let shared = (numbers, blocks::tint(state.block));
        if let Some(drawn) = self.shared.get(&shared) {
            return Ok(Some(*drawn));
        }
        let models = || {
            let numbers = shared.0.iter();
            numbers.filter_map(|number| self.baked.get(usize::from(*number)))
        };
        // Counted before they're gathered: every state may come this far.
        let count: usize = models().map(Vec::len).sum();
        if parts.faces() + count > self.source.limits.faces {
            return Err(Fault::OverABound);
        }
        let faces: Vec<_> = models().flatten().collect();
        let drawn = drawn(&faces, parts.faces()).ok_or(Fault::OverABound)?;
        for face in faces {
            parts.add_face(face, shared.1);
        }
        self.shared.insert(shared, drawn);
        Ok(Some(drawn))
    }

    fn block(&mut self, name: &'a str) -> Result<Option<Rc<Blockstate>>, Fault> {
        if let Some(known) = self.blocks.get(name) {
            return known.clone();
        }
        let source = &mut self.source;
        let file = source.read(&format!("blockstates/{name}.json"));
        let block = file.and_then(|file| {
            file.map(|json| Blockstate::read(&json, source.limits, &mut source.room).map(Rc::new))
                .transpose()
        });
        self.blocks.insert(name, block.clone());
        block
    }

    /// The number of a turned model's faces.
    fn number(&mut self, part: &Part) -> Result<Turned, Fault> {
        if let Some(known) = self.numbers.get(part) {
            return *known;
        }
        // Not noted, or each model that's one too many would be.
        if self.numbers.len() >= self.source.limits.turned {
            return Err(Fault::OverABound);
        }
        let number = self.bake(part);
        self.numbers.insert(part.clone(), number);
        number
    }

    fn bake(&mut self, part: &Part) -> Result<Turned, Fault> {
        if self.made >= self.source.limits.faces {
            return Err(Fault::OverABound);
        }
        let chain = self.chain(&part.model)?;
        // Before they're made: a model whose last face can't be drawn costs as much as one
        // that can.
        let made = self.made + chain.faces();
        if made > self.source.limits.faces {
            return Err(Fault::OverABound);
        }
        self.made = made;
        let (source, pictures) = (&mut self.source, &mut self.pictures);
        let limits = source.limits;
        let faces = bake(&chain, part.turn, part.lock, limits, |name| {
            pictures.number(name, source)
        })?;
        let number = Turned::try_from(self.baked.len()).map_err(|_| Fault::OverABound)?;
        self.baked.push(faces);
        Ok(number)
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
        let source = &mut self.source;
        let file = source.read(&format!("models/{name}.json"));
        let model = file.and_then(|file| {
            let json = file.ok_or(Fault::Unreadable)?;
            Model::read(&json, source.limits, &mut source.room).map(Rc::new)
        });
        self.models.insert(name.into(), model.clone());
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
