//! A block's `blockstates/<block>.json`: which models a state is put
//! together from, and how each is turned.
//!
//! A block has either variants, of which the state picks one by its
//! properties, or cases, of which every one that holds adds its model.
//! Where the game picks among several models by a block's place in the
//! world, this takes the first.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::limits::Limits;
use crate::name::StateName;
use crate::side::Turn;
use crate::zip::Fault;

/// A model of a state, turned.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Part {
    /// Its name, without `minecraft:`.
    pub(crate) model: String,
    pub(crate) turn: Turn,
    /// Whether its textures stay as the world lies instead of turning too.
    pub(crate) lock: bool,
}

/// What a block's file says, checked.
#[derive(Debug)]
pub(crate) enum Blockstate {
    Variants(Vec<(Vec<(String, String)>, Part)>),
    Cases(Vec<(Option<When>, Part)>),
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
    when: Option<When>,
    apply: Models,
}

/// What must hold for a case.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum When {
    Any(Any),
    All(All),
    /// Every property named has one of its values, parted by `|`.
    Is(BTreeMap<String, String>),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Any {
    #[serde(rename = "OR")]
    list: Vec<When>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct All {
    #[serde(rename = "AND")]
    list: Vec<When>,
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
            model: plain(first.name),
        })
    }
}

/// A name in the jar without `minecraft:`.
pub(crate) fn plain(name: String) -> String {
    match name.strip_prefix("minecraft:") {
        Some(plain) => plain.to_owned(),
        None => name,
    }
}

impl When {
    fn holds(&self, state: &StateName<'_>) -> bool {
        match self {
            Self::Any(any) => any.list.iter().any(|when| when.holds(state)),
            Self::All(all) => all.list.iter().all(|when| when.holds(state)),
            Self::Is(properties) => properties.iter().all(|(name, values)| {
                state
                    .property(name)
                    .is_some_and(|has| values.split('|').any(|value| value == has))
            }),
        }
    }
}

impl Blockstate {
    pub(crate) fn read(json: &[u8], limits: &Limits) -> Result<Self, Fault> {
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
                .map(|case| Some((case.when, case.apply.part()?)))
                .collect::<Option<_>>()
                .map(Self::Cases),
            _ => None,
        };
        read.ok_or(Fault::Unreadable)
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
                        .all(|(name, value)| state.property(name) == Some(value))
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
fn properties(key: &str) -> Option<Vec<(String, String)>> {
    key.split(',')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=')?;
            Some((name.to_owned(), value.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn models(json: &str, state: &str) -> Option<Vec<String>> {
        let read = Blockstate::read(json.as_bytes(), &Limits::SHIPPED).unwrap();
        let parts = read.parts(&StateName::parse(state, 128).unwrap())?;
        Some(parts.iter().map(|part| part.model.clone()).collect())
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
        let read = Blockstate::read(json.as_bytes(), &Limits::SHIPPED).unwrap();
        let state = StateName::parse("slab[half=bottom]", 64).unwrap();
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
        let read = Blockstate::read(nested(5_000).as_bytes(), &Limits::SHIPPED);
        assert_eq!(read.unwrap_err(), Fault::Unreadable);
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
    fn anything_else_is_unreadable(#[case] json: &str) {
        let read = Blockstate::read(json.as_bytes(), &Limits::SHIPPED);

        assert_eq!(read.unwrap_err(), Fault::Unreadable);
    }
}
