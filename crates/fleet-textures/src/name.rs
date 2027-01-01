//! A block state's name: `minecraft:oak_stairs[facing=east,half=bottom]`.
//!
//! It comes over the wire, from an agent that wrote it from its own list of
//! blocks. Here it's only text: it's compared with names in the jar and
//! never becomes a path.

use crate::limits::Limits;

/// A block and its properties, borrowed from the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StateName<'a> {
    /// Without `minecraft:`.
    pub(crate) block: &'a str,
    properties: Vec<(&'a str, &'a str)>,
}

impl<'a> StateName<'a> {
    /// `None` if it isn't the name of one of Minecraft's own block states,
    /// or is longer or has more properties than any.
    pub(crate) fn parse(name: &'a str, limits: &Limits) -> Option<Self> {
        if name.len() > limits.state_name {
            return None;
        }
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        let (block, list) = match name.split_once('[') {
            Some((block, list)) => (block, Some(list.strip_suffix(']')?)),
            None => (name, None),
        };
        let properties = list
            .into_iter()
            .flat_map(|list| list.split(','))
            .map(|pair| {
                pair.split_once('=')
                    .filter(|(name, value)| is_word(name) && is_word(value))
            })
            .collect::<Option<Vec<_>>>()?;
        (is_word(block) && properties.len() <= limits.properties)
            .then_some(Self { block, properties })
    }

    /// The value of the property `name`.
    pub(crate) fn property(&self, name: &str) -> Option<&'a str> {
        self.properties
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| *value)
    }
}

/// Whether `text` is made as Minecraft's own names of blocks, properties
/// and values are.
fn is_word(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case("minecraft:oak_stairs[facing=east,half=bottom]")]
    #[case("oak_stairs[facing=east,half=bottom]")]
    fn a_state_has_its_block_and_its_properties(#[case] name: &str) {
        let state = StateName::parse(name, &Limits::SHIPPED).unwrap();

        assert_eq!(state.block, "oak_stairs");
        assert_eq!(state.property("facing"), Some("east"));
        assert_eq!(state.property("half"), Some("bottom"));
        assert_eq!(state.property("shape"), None);
    }

    #[test]
    fn a_block_without_properties_is_a_state() {
        assert_eq!(
            StateName::parse("minecraft:stone", &Limits::SHIPPED)
                .unwrap()
                .block,
            "stone"
        );
    }

    #[rstest]
    #[case::empty("")]
    #[case::no_block("minecraft:")]
    #[case::only_properties("[a=b]")]
    #[case::open("stone[a=b")]
    #[case::behind_the_list("stone[a=b]c")]
    #[case::an_empty_list("stone[]")]
    #[case::no_value("stone[a]")]
    #[case::an_empty_value("stone[a=]")]
    #[case::another_game("modded:stone")]
    #[case::a_path("../../stone")]
    #[case::upper_case("Stone")]
    #[case::beyond_ascii("st\u{f6}ne")]
    fn anything_else_is_no_name(#[case] name: &str) {
        assert_eq!(StateName::parse(name, &Limits::SHIPPED), None);
    }

    #[test]
    fn a_name_is_read_up_to_its_bound() {
        let bound = |state_name| Limits {
            state_name,
            ..Limits::SHIPPED
        };

        assert!(StateName::parse("stone", &bound(5)).is_some());
        assert_eq!(StateName::parse("stone", &bound(4)), None);
    }

    #[test]
    fn a_name_has_no_more_properties_than_its_bound() {
        let bound = |properties| Limits {
            properties,
            ..Limits::SHIPPED
        };

        assert!(StateName::parse("stone[a=b,c=d]", &bound(2)).is_some());
        assert_eq!(StateName::parse("stone[a=b,c=d]", &bound(1)), None);
        assert!(StateName::parse("stone", &bound(0)).is_some());
    }
}
