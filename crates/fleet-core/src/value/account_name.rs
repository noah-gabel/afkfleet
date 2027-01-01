//! [`AccountName`]: the name of a linked account, whichever edition it
//! plays.

use core::fmt;

use super::{Gamertag, GamertagError, McUsername, McUsernameError};
use crate::account::Edition;

/// Why text isn't a valid [`AccountName`] of its edition. Neither variant
/// carries the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AccountNameError {
    /// It isn't a Java player's name.
    #[error(transparent)]
    Java(#[from] McUsernameError),
    /// It isn't a gamertag.
    #[error(transparent)]
    Bedrock(#[from] GamertagError),
}

/// The name of a linked account as its edition writes it: a Java player's
/// name, or a Bedrock player's gamertag, which may have spaces, letters of
/// other scripts and up to [`AccountName::MAX_LEN`] characters (ADR-0067).
///
/// What takes Java's names alone takes a [`McUsername`], so a gamertag can't
/// reach it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AccountName {
    /// A Java account's, a Microsoft account's as an offline one's.
    Java(McUsername),
    /// A Bedrock account's.
    Bedrock(Gamertag),
}

impl AccountName {
    /// The longest name of either edition, in characters.
    pub const MAX_LEN: usize = Gamertag::MAX_LEN;

    /// The name `text` of an account of this `edition`.
    ///
    /// # Errors
    /// An [`AccountNameError`] when the edition has no such name.
    pub fn try_new(edition: Edition, text: &str) -> Result<Self, AccountNameError> {
        Ok(match edition {
            Edition::Java => Self::Java(McUsername::try_from(text)?),
            Edition::Bedrock => Self::Bedrock(Gamertag::try_from(text)?),
        })
    }

    /// Returns the name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Java(name) => name.as_str(),
            Self::Bedrock(name) => name.as_str(),
        }
    }

    /// Returns the edition whose name it is.
    #[must_use]
    pub const fn edition(&self) -> Edition {
        match self {
            Self::Java(_) => Edition::Java,
            Self::Bedrock(_) => Edition::Bedrock,
        }
    }
}

impl From<McUsername> for AccountName {
    fn from(name: McUsername) -> Self {
        Self::Java(name)
    }
}

impl From<Gamertag> for AccountName {
    fn from(name: Gamertag) -> Self {
        Self::Bedrock(name)
    }
}

impl fmt::Display for AccountName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::java(Edition::Java, "AfkBot_1")]
    #[case::java_longest(Edition::Java, "A234567890123456")]
    #[case::bedrock(Edition::Bedrock, "Afk Bot#1234")]
    #[case::bedrock_as_java_writes_one(Edition::Bedrock, "AfkBot_1")]
    #[case::bedrock_longest(Edition::Bedrock, "A2345678901234567890123456789012")]
    fn a_name_is_read_as_its_edition_writes_it(#[case] edition: Edition, #[case] text: &str) {
        let name = AccountName::try_new(edition, text).unwrap();

        assert_eq!(name.edition(), edition);
        assert_eq!(name.as_str(), text);
        assert_eq!(name.to_string(), text);
    }

    #[rstest]
    #[case::a_gamertag_on_java(
        Edition::Java,
        "Afk Bot#1234",
        AccountNameError::Java(McUsernameError::InvalidChar { index: 3 })
    )]
    #[case::too_long_for_java(
        Edition::Java,
        "A2345678901234567",
        AccountNameError::Java(McUsernameError::InvalidLength { len: 17 })
    )]
    #[case::a_space_at_the_end(
        Edition::Bedrock,
        "AfkBot ",
        AccountNameError::Bedrock(GamertagError::NotPlain)
    )]
    #[case::empty(
        Edition::Bedrock,
        "",
        AccountNameError::Bedrock(GamertagError::InvalidLength { len: 0 })
    )]
    fn a_name_its_edition_doesnt_have_is_refused(
        #[case] edition: Edition,
        #[case] text: &str,
        #[case] error: AccountNameError,
    ) {
        assert_eq!(AccountName::try_new(edition, text), Err(error));
    }

    #[test]
    fn one_text_is_another_name_on_each_edition() {
        let java = AccountName::try_new(Edition::Java, "AfkBot1").unwrap();
        let bedrock = AccountName::try_new(Edition::Bedrock, "AfkBot1").unwrap();

        assert_ne!(java, bedrock);
        assert_eq!(java, "AfkBot1".parse::<McUsername>().unwrap().into());
        assert_eq!(bedrock, "AfkBot1".parse::<Gamertag>().unwrap().into());
    }

    #[test]
    fn no_edition_has_a_longer_name_than_the_bound() {
        let bounds = [McUsername::MAX_LEN, Gamertag::MAX_LEN];

        assert_eq!(bounds.into_iter().max(), Some(AccountName::MAX_LEN));
    }
}
