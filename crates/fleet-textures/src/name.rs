//! A block state's name: `minecraft:oak_stairs[facing=east,half=bottom]`.
//!
//! It comes over the wire, from an agent that wrote it from its own list of
//! blocks. Here it's only text: it's compared with names in the jar and
//! never becomes a path.

/// A block and its properties, borrowed from the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StateName<'a> {
    /// Without `minecraft:`.
    pub(crate) block: &'a str,
    properties: Vec<(&'a str, &'a str)>,
}

impl<'a> StateName<'a> {
    /// `None` if it isn't the name of one of Minecraft's own block states,
    /// or is longer than `most` bytes.
    pub(crate) fn parse(name: &'a str, most: usize) -> Option<Self> {
        if name.len() > most {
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
        is_word(block).then_some(Self { block, properties })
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
        let state = StateName::parse(name, 64).unwrap();

        assert_eq!(state.block, "oak_stairs");
        assert_eq!(state.property("facing"), Some("east"));
        assert_eq!(state.property("half"), Some("bottom"));
        assert_eq!(state.property("shape"), None);
    }

    #[test]
    fn a_block_without_properties_is_a_state() {
        assert_eq!(
            StateName::parse("minecraft:stone", 64).unwrap().block,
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
        assert_eq!(StateName::parse(name, 64), None);
    }

    #[test]
    fn a_name_is_read_up_to_its_bound() {
        assert!(StateName::parse("stone", 5).is_some());
        assert_eq!(StateName::parse("stone", 4), None);
    }
}
