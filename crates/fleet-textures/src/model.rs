//! A model's file, `models/block/<name>.json`: boxes with a texture on each
//! face, by a name that the model or one of its parents gives a picture.

use std::collections::BTreeMap;
use std::rc::Rc;

use serde::{Deserialize, Deserializer};

use crate::blockstate::plain;
use crate::kept::Size;
use crate::limits::Limits;
use crate::side::Side;
use crate::zip::Fault;

/// One model's file. What it doesn't say, its parent does.
///
/// Keys that aren't here are for other uses of a model (how an item is held,
/// what a tool wrote for itself) or for light, which the live view has none of.
#[derive(Debug, Deserialize)]
pub(crate) struct Model {
    pub(crate) parent: Option<Box<str>>,
    /// Sorted by their names, each there once.
    #[serde(default, deserialize_with = "sorted")]
    textures: Textures,
    elements: Option<Box<[Element]>>,
}

/// Names of textures, each with what it stands for.
type Textures = Box<[(Box<str>, Texture)]>;

fn sorted<'de, D: Deserializer<'de>>(from: D) -> Result<Textures, D::Error> {
    Ok(BTreeMap::deserialize(from)?.into_iter().collect())
}

/// What a texture's name stands for.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Texture {
    /// A picture, or behind a `#` another name.
    Name(Box<str>),
    Sprite {
        sprite: Box<str>,
        #[serde(default)]
        force_translucent: bool,
    },
}

/// A box in sixteenths of a block.
#[derive(Debug, Deserialize)]
pub(crate) struct Element {
    pub(crate) from: [f64; 3],
    pub(crate) to: [f64; 3],
    pub(crate) rotation: Option<Rotation>,
    /// The side its faces are lit like, whichever way they look.
    #[serde(rename = "shade_direction_override")]
    pub(crate) shade: Option<Side>,
    #[serde(default)]
    pub(crate) faces: Faces,
}

/// How a box is turned: around one axis, or around each of the three.
#[derive(Debug, Deserialize)]
pub(crate) struct Rotation {
    #[serde(default = "middle")]
    pub(crate) origin: [f64; 3],
    axis: Option<Axis>,
    #[serde(default)]
    angle: f64,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    #[serde(default)]
    z: f64,
    /// Whether the box is stretched to reach as far as before it turned.
    #[serde(default)]
    pub(crate) rescale: bool,
}

const fn middle() -> [f64; 3] {
    [8.0; 3]
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Axis {
    X,
    Y,
    Z,
}

impl Rotation {
    /// The angles around x, y and z, in degrees.
    pub(crate) const fn angles(&self) -> [f64; 3] {
        match self.axis {
            Some(Axis::X) => [self.angle, 0.0, 0.0],
            Some(Axis::Y) => [0.0, self.angle, 0.0],
            Some(Axis::Z) => [0.0, 0.0, self.angle],
            None => [self.x, self.y, self.z],
        }
    }
}

/// A box's faces. One that isn't named isn't drawn.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Faces {
    down: Option<Face>,
    up: Option<Face>,
    north: Option<Face>,
    south: Option<Face>,
    west: Option<Face>,
    east: Option<Face>,
}

impl Faces {
    /// The faces with their sides, always in the same order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (Side, &Face)> {
        let faces = [
            &self.down,
            &self.up,
            &self.north,
            &self.south,
            &self.west,
            &self.east,
        ];
        Side::ALL
            .into_iter()
            .zip(faces)
            .filter_map(|(side, face)| Some((side, face.as_ref()?)))
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct Face {
    /// Its part of the texture: left, top, right and bottom, in sixteenths.
    pub(crate) uv: Option<[f64; 4]>,
    pub(crate) texture: Box<str>,
    /// The neighbour that hides it.
    pub(crate) cullface: Option<Side>,
    /// How far its texture is turned, in degrees.
    #[serde(default)]
    pub(crate) rotation: i32,
    #[serde(default = "untinted")]
    tintindex: i32,
}

const fn untinted() -> i32 {
    -1
}

impl Face {
    /// Whether the game may colour it.
    pub(crate) const fn is_tinted(&self) -> bool {
        self.tintindex >= 0
    }
}

impl Model {
    /// Reads a model's file. `room` is how much memory what's parsed for a
    /// pack may still take; what this file takes is taken from it.
    pub(crate) fn read(json: &[u8], limits: &Limits, room: &mut usize) -> Result<Self, Fault> {
        let mut model: Self = serde_json::from_slice(json).map_err(|_| Fault::Unreadable)?;
        if model.elements.as_deref().map_or(0, <[_]>::len) > limits.elements {
            return Err(Fault::OverABound);
        }
        model.parent = model.parent.map(|name| plain(&name).into());
        model.size().fit(limits, room)?;
        Ok(model)
    }

    fn size(&self) -> Size {
        let mut size = Size::of::<Self>();
        if let Some(parent) = &self.parent {
            size.text(parent);
        }
        size.list(&self.textures);
        for (name, texture) in &self.textures {
            let (Texture::Name(picture)
            | Texture::Sprite {
                sprite: picture, ..
            }) = texture;
            size.text(name);
            size.text(picture);
        }
        let elements = self.elements.as_deref().unwrap_or_default();
        size.list(elements);
        for (_, face) in elements.iter().flat_map(|element| element.faces.iter()) {
            size.text(&face.texture);
        }
        size
    }

    /// The texture a name stands for in this model alone.
    fn texture(&self, name: &str) -> Option<&Texture> {
        let place = self
            .textures
            .binary_search_by(|(known, _)| (**known).cmp(name));
        self.textures.get(place.ok()?).map(|(_, texture)| texture)
    }
}

/// A model and its parents, itself first. They're shared, never copied, so
/// a parent of a thousand models is in memory once.
#[derive(Debug, Clone)]
pub(crate) struct Chain(pub(crate) Vec<Rc<Model>>);

impl Chain {
    /// The boxes: those of the first in the chain that has any of its own.
    pub(crate) fn elements(&self) -> &[Element] {
        self.0
            .iter()
            .find_map(|model| model.elements.as_deref())
            .unwrap_or_default()
    }

    /// How many faces the boxes have, drawn or not.
    pub(crate) fn faces(&self) -> usize {
        let faces = |element: &Element| element.faces.iter().count();
        self.elements().iter().map(faces).sum()
    }

    /// The picture a face's texture, always a name, stands for, without `minecraft:`, and
    /// whether it's drawn as something one sees through.
    pub(crate) fn picture(&self, texture: &str, limits: &Limits) -> Result<(&str, bool), Fault> {
        let mut name = texture.strip_prefix('#').unwrap_or(texture);
        for _ in 0..limits.references {
            let texture = self.0.iter().find_map(|model| model.texture(name));
            let (picture, translucent) = match texture.ok_or(Fault::Unreadable)? {
                Texture::Name(text) => match text.strip_prefix('#') {
                    Some(next) => {
                        name = next;
                        continue;
                    }
                    None => (&**text, false),
                },
                Texture::Sprite {
                    sprite,
                    force_translucent,
                } => (&**sprite, *force_translucent),
            };
            return Ok((plain(picture), translucent));
        }
        Err(Fault::OverABound)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn read(json: &str) -> Result<Model, Fault> {
        Model::read(json.as_bytes(), &Limits::SHIPPED, &mut { usize::MAX })
    }

    fn chain(models: &[&str]) -> Chain {
        let read = |json: &&str| Rc::new(read(json).unwrap());
        Chain(models.iter().map(read).collect())
    }

    #[test]
    fn a_child_gives_its_parents_names_their_pictures() {
        let chain = chain(&[
            r#"{"parent": "minecraft:block/cube", "textures": {"side": "minecraft:block/planks"}}"#,
            r##"{"textures": {"north": "#side", "side": "block/other", "up": "block/top"}}"##,
        ]);

        let picture = |name| chain.picture(name, &Limits::SHIPPED);
        assert_eq!(picture("#north"), Ok(("block/planks", false)));
        assert_eq!(picture("#up"), Ok(("block/top", false)));
        // One of the game's own models leaves the # out.
        assert_eq!(picture("up"), Ok(("block/top", false)));
        assert_eq!(picture("#down"), Err(Fault::Unreadable));
        assert_eq!(picture("block/top"), Err(Fault::Unreadable));
        assert_eq!(chain.0[0].parent.as_deref(), Some("block/cube"));
    }

    #[test]
    fn a_texture_may_say_that_one_sees_through_it() {
        let chain = chain(&[r#"{"textures": {
            "glass": {"sprite": "minecraft:block/pane", "force_translucent": true},
            "frame": {"sprite": "block/frame"}
        }}"#]);

        let picture = |name| chain.picture(name, &Limits::SHIPPED);
        assert_eq!(picture("#glass"), Ok(("block/pane", true)));
        assert_eq!(picture("#frame"), Ok(("block/frame", false)));
    }

    #[test]
    fn a_name_that_leads_to_itself_ends_at_the_bound() {
        let chain = chain(&[r##"{"textures": {"a": "#b", "b": "#a"}}"##]);

        assert_eq!(
            chain.picture("#a", &Limits::SHIPPED),
            Err(Fault::OverABound)
        );
    }

    #[test]
    fn the_first_boxes_in_the_chain_count() {
        let chain = chain(&[
            r"{}",
            r#"{"elements": [{"from": [0, 0, 0], "to": [16, 8, 16]}]}"#,
            r#"{"elements": []}"#,
        ]);

        assert_eq!(chain.elements().len(), 1);
    }

    #[test]
    fn everything_a_models_file_leaves_in_memory_is_counted() {
        const BLOCK: usize = 32;
        let kept = |json: &str| {
            let mut room = usize::MAX;
            Model::read(json.as_bytes(), &Limits::SHIPPED, &mut room).unwrap();
            usize::MAX - room
        };
        let texts = |lengths: &[usize]| lengths.iter().map(|length| length + BLOCK).sum::<usize>();
        let shared = size_of::<Model>() + 2 * size_of::<usize>() + BLOCK;

        assert_eq!(
            kept(r#"{"elements": [], "display": {"not": ["kept"]}}"#),
            shared
        );
        assert_eq!(
            kept(r#"{"parent": "minecraft:block/a"}"#),
            shared + texts(&[7])
        );
        assert_eq!(
            kept(r#"{"textures": {"a": "bc", "def": {"sprite": "ghij"}}}"#),
            shared + (2 * size_of::<(Box<str>, Texture)>() + BLOCK) + texts(&[1, 2, 3, 4])
        );
        assert_eq!(
            kept(
                r##"{"elements": [
                    {"from": [0, 0, 0], "to": [1, 1, 1],
                     "faces": {"up": {"texture": "#a"}, "down": {"texture": "#bc"}}},
                    {"from": [0, 0, 0], "to": [1, 1, 1], "faces": {"west": {"texture": "d"}}},
                    {"from": [0, 0, 0], "to": [1, 1, 1]}
                ]}"##
            ),
            shared + (3 * size_of::<Element>() + BLOCK) + texts(&[2, 3, 1])
        );
    }

    #[test]
    fn a_model_has_the_faces_of_its_boxes_and_of_its_parents_without_any() {
        let boxes = r##"{"elements": [
            {"from": [0, 0, 0], "to": [1, 1, 1],
             "faces": {"up": {"texture": "#a"}, "down": {"texture": "#a"}}},
            {"from": [0, 0, 0], "to": [0, 0, 0], "faces": {"west": {"texture": "#a"}}}
        ]}"##;

        assert_eq!(chain(&["{}", boxes]).faces(), 3);
        assert_eq!(chain(&["{}"]).faces(), 0);
    }

    #[rstest]
    #[case::no_json("")]
    #[case::two_numbers(r#"{"elements": [{"from": [0, 0], "to": [16, 16, 16]}]}"#)]
    #[case::a_seventh_side(
        r##"{"elements": [{"from": [0, 0, 0], "to": [1, 1, 1],
            "faces": {"up": {"texture": "#a", "cullface": "top"}}}]}"##
    )]
    #[case::a_texture_of_numbers(r#"{"textures": {"a": 1}}"#)]
    fn anything_else_is_unreadable(#[case] json: &str) {
        assert_eq!(read(json).unwrap_err(), Fault::Unreadable);
    }
}
