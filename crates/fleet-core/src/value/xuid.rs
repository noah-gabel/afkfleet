//! [`Xuid`]: an Xbox account's number.

use core::fmt;
use core::num::NonZeroU64;
use core::str::FromStr;

/// Why a number or a text isn't a valid [`Xuid`]. Neither variant carries the
/// input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum XuidError {
    /// The number 0, which no account has.
    #[error("0 isn't an Xbox ID")]
    Zero,
    /// The text isn't a number written the one way: digits alone, without a
    /// 0 in front.
    #[error("an Xbox ID is written in digits, without a 0 in front")]
    Malformed,
}

/// An Xbox account's ID: the identity of a Bedrock account, which has no Java
/// UUID.
///
/// Any number but 0. Its one text is the decimal number, the form Microsoft's
/// services and a login's token write it in, so one account has exactly one
/// text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Xuid(NonZeroU64);

impl Xuid {
    /// The number itself.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

impl TryFrom<u64> for Xuid {
    type Error = XuidError;

    fn try_from(number: u64) -> Result<Self, XuidError> {
        NonZeroU64::new(number).map(Self).ok_or(XuidError::Zero)
    }
}

impl FromStr for Xuid {
    type Err = XuidError;

    /// Reads exactly the text [`fmt::Display`] writes.
    fn from_str(text: &str) -> Result<Self, XuidError> {
        let number: u64 = text.parse().map_err(|_| XuidError::Malformed)?;
        // The parser also takes a `+` and zeros in front.
        if number.to_string() != text {
            return Err(XuidError::Malformed);
        }
        Self::try_from(number)
    }
}

impl fmt::Display for Xuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::typical("2535400000000001", 2_535_400_000_000_001)]
    #[case::smallest("1", 1)]
    #[case::largest("18446744073709551615", u64::MAX)]
    fn reads_and_writes_the_decimal_number(#[case] text: &str, #[case] number: u64) {
        let xuid: Xuid = text.parse().unwrap();

        assert_eq!(xuid.get(), number);
        assert_eq!(xuid.to_string(), text);
        assert_eq!(Xuid::try_from(number), Ok(xuid));
    }

    #[test]
    fn zero_is_refused() {
        assert_eq!(Xuid::try_from(0), Err(XuidError::Zero));
        assert_eq!("0".parse::<Xuid>(), Err(XuidError::Zero));
    }

    #[rstest]
    #[case::empty("")]
    #[case::a_zero_in_front("02535400000000001")]
    #[case::a_plus("+2535400000000001")]
    #[case::a_minus("-1")]
    #[case::a_space("2535400000000001 ")]
    #[case::hexadecimal("0x9")]
    #[case::one_over_64_bits("18446744073709551616")]
    fn any_other_spelling_is_malformed(#[case] text: &str) {
        assert_eq!(text.parse::<Xuid>(), Err(XuidError::Malformed));
    }

    proptest! {
        #[test]
        fn parsing_never_panics(text in any::<String>()) {
            let _ = text.parse::<Xuid>();
        }

        #[test]
        fn every_number_but_0_round_trips_through_its_text(number in 1_u64..) {
            let xuid = Xuid::try_from(number).unwrap();

            prop_assert_eq!(xuid.get(), number);
            prop_assert_eq!(xuid.to_string().parse::<Xuid>(), Ok(xuid));
        }
    }
}
