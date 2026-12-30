//! [`Gamertag`]: the name of an Xbox account, and so of a Bedrock player.

use core::fmt;
use core::str::FromStr;

use crate::text::{self, LineBreaks};

/// Why text isn't a valid [`Gamertag`]. Neither variant carries the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GamertagError {
    /// The name is empty or too long.
    #[error("a gamertag has 1 to {max} characters, not {len}", max = Gamertag::MAX_LEN)]
    InvalidLength {
        /// The name's length in characters.
        len: usize,
    },
    /// The name has a space at an end, or a character that can't be shown as
    /// it is: a control character, `§`, a text-direction mark or an invisible
    /// one.
    #[error("a gamertag has no space at its ends and only characters that show")]
    NotPlain,
}

/// An Xbox account's name as a Bedrock server sees it: 1 to
/// [`Gamertag::MAX_LEN`] characters.
///
/// It isn't a [`McUsername`](super::McUsername): it may have spaces, letters
/// of other scripts, and `#` with a number behind it. The bound holds the
/// longest form Xbox gives a name: 12 letters with a mark on each, `#` and
/// its number. The case and the spaces inside are kept as given.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Gamertag(String);

impl Gamertag {
    /// The longest name, in characters.
    pub const MAX_LEN: usize = 32;

    /// Returns the name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for Gamertag {
    type Error = GamertagError;

    fn try_from(text: &str) -> Result<Self, GamertagError> {
        let len = text.chars().count();
        if !(1..=Self::MAX_LEN).contains(&len) {
            return Err(GamertagError::InvalidLength { len });
        }
        // What the sanitizer would change can't be shown as it is.
        let plain = text::sanitize(text, Self::MAX_LEN, LineBreaks::Strip).text;
        if plain != text || text.trim() != text {
            return Err(GamertagError::NotPlain);
        }
        Ok(Self(plain))
    }
}

impl FromStr for Gamertag {
    type Err = GamertagError;

    fn from_str(text: &str) -> Result<Self, GamertagError> {
        Self::try_from(text)
    }
}

impl From<Gamertag> for String {
    fn from(name: Gamertag) -> Self {
        name.0
    }
}

impl fmt::Display for Gamertag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::classic("AfkBot1")]
    #[case::one_character("A")]
    #[case::with_spaces("Afk Bot One")]
    #[case::with_a_number("AfkBot#1234")]
    #[case::other_letters("Бот Один")]
    #[case::with_marks("बॉट")]
    #[case::longest("A2345678901234567890123456789012")]
    fn accepts(#[case] input: &str) {
        let name = Gamertag::try_from(input).unwrap();

        assert_eq!(name.as_str(), input);
        assert_eq!(name.to_string(), input);
        assert_eq!(input.parse(), Ok(name.clone()));
        assert_eq!(String::from(name), input);
    }

    #[rstest]
    #[case::empty("", GamertagError::InvalidLength { len: 0 })]
    #[case::too_long("A23456789012345678901234567890123", GamertagError::InvalidLength { len: 33 })]
    #[case::a_space_before(" AfkBot1", GamertagError::NotPlain)]
    #[case::a_space_behind("AfkBot1 ", GamertagError::NotPlain)]
    #[case::only_a_space(" ", GamertagError::NotPlain)]
    #[case::a_line_break("Afk\nBot", GamertagError::NotPlain)]
    #[case::a_nul("Afk\0Bot", GamertagError::NotPlain)]
    #[case::a_formatting_code("§cAfkBot", GamertagError::NotPlain)]
    #[case::a_text_direction("Afk\u{202E}Bot", GamertagError::NotPlain)]
    #[case::an_invisible_character("Afk\u{200B}Bot", GamertagError::NotPlain)]
    fn rejects(#[case] input: &str, #[case] error: GamertagError) {
        assert_eq!(Gamertag::try_from(input), Err(error));
    }

    #[test]
    fn length_counts_characters_not_bytes() {
        let name = "Б".repeat(Gamertag::MAX_LEN);

        assert_eq!(Gamertag::try_from(name.as_str()).unwrap().as_str(), name);
    }

    proptest! {
        #[test]
        fn never_panics_and_keeps_what_it_takes(text in any::<String>()) {
            if let Ok(name) = Gamertag::try_from(text.as_str()) {
                prop_assert_eq!(name.as_str(), text);
            }
        }

        #[test]
        fn plain_names_round_trip(text in "[A-Za-z0-9]([A-Za-z0-9 #]{0,30}[A-Za-z0-9])?") {
            let name = Gamertag::try_from(text.as_str()).unwrap();

            prop_assert_eq!(name.to_string(), text);
        }
    }
}
