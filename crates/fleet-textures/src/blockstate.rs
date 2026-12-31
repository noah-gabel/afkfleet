//! A block's `blockstates/<block>.json`: which models a state is put
//! together from, and how each is turned.
//!
//! A block has either variants, of which the state picks one by its
//! properties, or cases, of which every one that holds adds its model.
//! Where the game picks among several models by a block's place in the
//! world, this takes the first.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::kept::Size;
use crate::limits::Limits;
use crate::name::StateName;
use crate::side::Turn;
use crate::zip::Fault;

/// A model of a state, turned.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Part {
    /// Its name, without `minecraft:`.
    pub(crate) model: Box<str>,
    pub(crate) turn: Turn,
    /// Whether its textures stay as the world lies instead of turning too.
    pub(crate) lock: bool,
}

/// What a block's file says, checked.
#[derive(Debug)]
pub(crate) enum Blockstate {
    Variants(Box<[(Properties, Part)]>),
    Cases(Box<[(Option<When>, Part)]>),
}

/// Names of properties, each with its value.
type Properties = Box<[(Box<str>, Box<str>)]>;

/// What must hold for a case.
#[derive(Debug)]
pub(crate) enum When {
    Any(Box<[Self]>),
    All(Box<[Self]>),
    /// Every property named has one of its values, parted by `|`.
    Is(Properties),
}

/// The file as it's written.
#[derive(Deserialize)]
struct Written {
    /// By name, so that the order never depends on how a map is kept.
    variants: Option<BTreeMap<String, Models>>,
    multipart: Option<Vec<Case>>,
}

#[derive(Deserialize)]
struct Case {
    when: Option<Condition>,
    apply: Models,
}

/// A [`When`] as it's written: one of the two lists, or properties.
///
/// Not an untagged enum of the three: to try one after the other, serde
/// copies all that's inside, again at every level of a list in a list.
#[derive(Deserialize)]
struct Condition {
    #[serde(rename = "OR")]
    any: Option<Vec<Self>>,
    #[serde(rename = "AND")]
    all: Option<Vec<Self>>,
    #[serde(flatten)]
    properties: BTreeMap<Box<str>, Box<str>>,
}

/// One model, or several to pick from.
#[derive(Deserialize)]
#[serde(untagged)]
enum Models {
    One(Model),
    Several(Vec<Model>),
}

#[derive(Deserialize)]
struct Model {
    #[serde(rename = "model")]
    name: String,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    z: i32,
    #[serde(default)]
    uvlock: bool,
}

impl Models {
    /// The first model, `None` if there's none or it's turned by no quarter.
    fn part(self) -> Option<Part> {
        let first = match self {
            Self::One(model) => model,
            Self::Several(list) => list.into_iter().next()?,
        };
        Some(Part {
            turn: Turn::of_degrees(first.x, first.y, first.z)?,
            lock: first.uvlock,
            model: plain(&first.name).into(),
        })
    }
}

/// A name in the jar without `minecraft:`.
pub(crate) fn plain(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

impl When {
    /// `None` if it's more than one of the three at once.
    fn of(written: Condition) -> Option<Self> {
        let list = |list: Vec<Condition>| list.into_iter().map(Self::of).collect::<Option<_>>();
        match (written.any, written.all, written.properties) {
            (Some(any), None, properties) if properties.is_empty() => list(any).map(Self::Any),
            (None, Some(all), properties) if properties.is_empty() => list(all).map(Self::All),
            (None, None, properties) => Some(Self::Is(properties.into_iter().collect())),
            _ => None,
        }
    }

    fn holds(&self, state: &StateName<'_>) -> bool {
        match self {
            Self::Any(list) => list.iter().any(|when| when.holds(state)),
            Self::All(list) => list.iter().all(|when| when.holds(state)),
            Self::Is(properties) => properties.iter().all(|(name, values)| {
                state
                    .property(name)
                    .is_some_and(|has| values.split('|').any(|value| value == has))
            }),
        }
    }

    fn measure(&self, size: &mut Size) {
        size.conditions += 1;
        match self {
            Self::Any(list) | Self::All(list) => {
                size.list(list);
                for when in list {
                    when.measure(size);
                }
            }
            Self::Is(properties) => measure(properties, size),
        }
    }
}

fn measure(properties: &Properties, size: &mut Size) {
    size.list(properties);
    for (name, values) in properties {
        size.text(name);
        size.text(values);
        size.conditions += values.split('|').count();
    }
}

impl Blockstate {
    /// Reads a block's file. `room` is how much memory what's parsed for a
    /// pack may still take; what this file takes is taken from it.
    pub(crate) fn read(json: &[u8], limits: &Limits, room: &mut usize) -> Result<Self, Fault> {
        let written: Written = serde_json::from_slice(json).map_err(|_| Fault::Unreadable)?;
        let choices = written.variants.as_ref().map_or(0, BTreeMap::len)
            + written.multipart.as_ref().map_or(0, Vec::len);
        if choices > limits.choices {
            return Err(Fault::OverABound);
        }
        let read = match written {
            Written {
                variants: Some(variants),
                multipart: None,
            } => variants
                .into_iter()
                .map(|(key, models)| Some((properties(&key)?, models.part()?)))
                .collect::<Option<_>>()
                .map(Self::Variants),
            Written {
                variants: None,
                multipart: Some(cases),
            } => cases
                .into_iter()
                .map(|case| {
                    let when = match case.when {
                        Some(when) => Some(When::of(when)?),
                        None => None,
                    };
                    Some((when, case.apply.part()?))
                })
                .collect::<Option<_>>()
                .map(Self::Cases),
            _ => None,
        };
        let read = read.ok_or(Fault::Unreadable)?;
        read.size().fit(limits, room)?;
        Ok(read)
    }

    fn size(&self) -> Size {
        let mut size = Size::of::<Self>();
        match self {
            Self::Variants(variants) => {
                size.list(variants);
                for (properties, part) in variants {
                    measure(properties, &mut size);
                    size.text(&part.model);
                }
            }
            Self::Cases(cases) => {
                size.list(cases);
                for (when, part) in cases {
                    if let Some(when) = when {
                        when.measure(&mut size);
                    }
                    size.text(&part.model);
                }
            }
        }
        size
    }

    /// The models `state` is put together from: `None` if the block has no
    /// such state, and none at all where no case holds.
    pub(crate) fn parts(&self, state: &StateName<'_>) -> Option<Vec<&Part>> {
        match self {
            Self::Variants(variants) => variants
                .iter()
                .find(|(properties, _)| {
                    properties
                        .iter()
                        .all(|(name, value)| state.property(name) == Some(&**value))
                })
                .map(|(_, part)| vec![part]),
            Self::Cases(cases) => Some(
                cases
                    .iter()
                    .filter(|(when, _)| when.as_ref().is_none_or(|when| when.holds(state)))
                    .map(|(_, part)| part)
                    .collect(),
            ),
        }
    }
}

/// A variant's name, `facing=east,half=bottom` or nothing, as its properties.
fn properties(key: &str) -> Option<Properties> {
    key.split(',')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=')?;
            Some((name.into(), value.into()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn read(json: &str) -> Result<Blockstate, Fault> {
        Blockstate::read(json.as_bytes(), &Limits::SHIPPED, &mut { usize::MAX })
    }

    fn models(json: &str, state: &str) -> Option<Vec<String>> {
        let read = read(json).unwrap();
        let parts = read.parts(&StateName::parse(state, &Limits::SHIPPED).unwrap())?;
        Some(parts.iter().map(|part| part.model.to_string()).collect())
    }

    #[test]
    fn a_state_picks_its_variant() {
        let json = r#"{"variants": {
            "half=top": {"model": "minecraft:block/top"},
            "half=bottom": {"model": "block/bottom", "x": 180, "uvlock": true}
        }}"#;

        assert_eq!(models(json, "slab[half=top]").unwrap(), ["block/top"]);
        assert_eq!(models(json, "slab[half=bottom]").unwrap(), ["block/bottom"]);
        assert_eq!(models(json, "slab[half=middle]"), None);
        let read = read(json).unwrap();
        let state = StateName::parse("slab[half=bottom]", &Limits::SHIPPED).unwrap();
        let part = read.parts(&state).unwrap()[0].clone();
        assert!(part.lock);
        assert_eq!(part.turn, Turn::of_degrees(180, 0, 0).unwrap());
    }

    #[test]
    fn of_several_models_the_first_is_taken() {
        let json = r#"{"variants": {"": [{"model": "block/a"}, {"model": "block/b"}]}}"#;

        assert_eq!(models(json, "stone").unwrap(), ["block/a"]);
    }

    #[rstest]
    #[case::every_case_that_holds("wall[north=low,up=true]", &["block/post", "block/side"])]
    #[case::one_of_the_values("wall[north=tall,up=false]", &["block/side"])]
    #[case::one_of_the_conditions("wall[north=none,south=low,up=false]", &["block/end"])]
    #[case::all_of_the_conditions("wall[east=low,west=low]", &["block/long"])]
    #[case::none("wall[north=none]", &[])]
    fn a_state_is_put_together_from_its_cases(#[case] state: &str, #[case] expected: &[&str]) {
        let json = r#"{"multipart": [
            {"when": {"up": "true"}, "apply": {"model": "block/post"}},
            {"when": {"north": "low|tall"}, "apply": {"model": "block/side"}},
            {"when": {"OR": [{"south": "low"}, {"south": "tall"}]}, "apply": {"model": "block/end"}},
            {"when": {"AND": [{"east": "low"}, {"west": "low"}]}, "apply": {"model": "block/long"}}
        ]}"#;

        assert_eq!(models(json, state).unwrap(), expected);
    }

    #[test]
    fn a_condition_in_conditions_is_read_as_deep_as_json_is() {
        let nested = |depth: usize| {
            let (open, close) = (r#"{"OR": ["#.repeat(depth), "]}".repeat(depth));
            let when = format!(r#"{open}{{"up": "true"}}{close}"#);
            format!(r#"{{"multipart": [{{"when": {when}, "apply": {{"model": "a"}}}}]}}"#)
        };

        assert_eq!(models(&nested(20), "wall[up=true]").unwrap(), ["a"]);
        assert_eq!(models(&nested(20), "wall[up=false]").unwrap(), [""; 0]);
        assert_eq!(read(&nested(5_000)).unwrap_err(), Fault::Unreadable);
    }

    /// The memory a block's file takes up once it's parsed.
    fn kept(json: &str) -> usize {
        let mut room = usize::MAX;
        Blockstate::read(json.as_bytes(), &Limits::SHIPPED, &mut room).unwrap();
        usize::MAX - room
    }

    #[test]
    fn everything_a_blocks_file_leaves_in_memory_is_counted() {
        const BLOCK: usize = 32;
        let texts = |lengths: &[usize]| lengths.iter().map(|length| length + BLOCK).sum::<usize>();
        let shared = size_of::<Blockstate>() + 2 * size_of::<usize>() + BLOCK;
        let property = size_of::<(Box<str>, Box<str>)>();

        assert_eq!(kept(r#"{"multipart": []}"#), shared);
        assert_eq!(
            kept(
                r#"{"variants": {
                    "a=bc,def=g": {"model": "minecraft:block/a"},
                    "": [{"model": "b"}, {"model": "not kept"}]
                }}"#
            ),
            shared
                + (2 * size_of::<(Properties, Part)>() + BLOCK)
                + (2 * property + BLOCK)
                + texts(&[1, 2, 3, 1, 7, 1])
        );
        assert_eq!(
            kept(
                r#"{"multipart": [
                    {"when": {"OR": [{"a": "b|c"}, {"AND": [{}, {}, {}]}]}, "apply": {"model": "ab"}},
                    {"apply": {"model": "c"}}
                ]}"#
            ),
            shared
                + (2 * size_of::<(Option<When>, Part)>() + BLOCK)
                + (2 * size_of::<When>() + BLOCK)
                + (3 * size_of::<When>() + BLOCK)
                + (property + BLOCK)
                + texts(&[1, 3, 2, 1])
        );
    }

    #[rstest]
    #[case::no_json("{")]
    #[case::neither("{}")]
    #[case::both(r#"{"variants": {"": {"model": "a"}}, "multipart": []}"#)]
    #[case::no_model(r#"{"variants": {"": {}}}"#)]
    #[case::an_empty_list(r#"{"variants": {"": []}}"#)]
    #[case::an_odd_angle(r#"{"variants": {"": {"model": "a", "y": 45}}}"#)]
    #[case::a_key_without_a_value(r#"{"variants": {"half": {"model": "a"}}}"#)]
    #[case::or_beside_a_property(
        r#"{"multipart": [{"when": {"OR": [], "up": "true"}, "apply": {"model": "a"}}]}"#
    )]
    #[case::or_beside_and(
        r#"{"multipart": [{"when": {"OR": [], "AND": []}, "apply": {"model": "a"}}]}"#
    )]
    #[case::an_odd_condition_in_a_list(
        r#"{"multipart": [{"when": {"OR": [{"AND": [], "up": "true"}]}, "apply": {"model": "a"}}]}"#
    )]
    #[case::a_condition_of_numbers(
        r#"{"multipart": [{"when": {"up": 1}, "apply": {"model": "a"}}]}"#
    )]
    fn anything_else_is_unreadable(#[case] json: &str) {
        assert_eq!(read(json).unwrap_err(), Fault::Unreadable);
    }
}
