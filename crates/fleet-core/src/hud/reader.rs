//! Reading one value from a sidebar by its label: [`Label`], [`ValueKind`]
//! and what a read gives ([`ValueRead`]).

use super::text::{HudText, Piece};
use crate::script::amount::{DecimalMark, parse_amount};
use crate::script::menu::ServerText;

/// The words a line begins with, by which its value is found: `Money`.
///
/// Never a line's place or its icon (the user's rule, Plan.md P18.3).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Label(String);

/// Why a text is no [`Label`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LabelError {
    /// There's nothing in it but spaces.
    #[error("a label can't be empty")]
    Empty,
    /// It's longer than [`Label::MAX_CHARS`].
    #[error("a label has at most {} characters", Label::MAX_CHARS)]
    TooLong,
    /// It holds a character no line keeps, or an icon.
    #[error("a label can't hold formatting codes, icons or invisible characters")]
    NotPlain,
}

impl Label {
    /// The most characters of a label.
    pub const MAX_CHARS: usize = 32;

    /// The label `text`, without the spaces around it.
    ///
    /// # Errors
    /// A [`LabelError`] for a text no line could begin with: an empty one,
    /// one that's too long, and one with a character that a line's text never
    /// holds or that stands for an icon there.
    pub fn try_new(text: &str) -> Result<Self, LabelError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(LabelError::Empty);
        }
        if text.chars().count() > Self::MAX_CHARS {
            return Err(LabelError::TooLong);
        }
        let as_drawn: HudText = [Piece::Text(text)].into_iter().collect();
        if as_drawn.as_str() != text || text.contains(HudText::ICON) {
            return Err(LabelError::NotPlain);
        }
        Ok(Self(text.to_owned()))
    }

    /// The label's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether `rest`, what follows the label on its line, begins with a `-`
    /// that may only divide the two. Right behind a label it's a sign for
    /// certain only after `:` and `=`, which divide the two themselves;
    /// `Money €-5` can mean either. That's narrower than [`is_a_sign_behind`]
    /// and a script's `number(text)`, which take it for a sign after every
    /// character that's no letter or digit.
    pub(super) fn is_parted_by_a_dash(&self, rest: &str) -> bool {
        rest.starts_with('-') && !self.as_str().ends_with([':', '='])
    }

    /// Whether `text`, a line's text with its icons marked, begins with this
    /// label; `goes_on` if more is drawn behind it than is known.
    pub(super) fn begins<'a>(&self, text: &'a str, goes_on: bool) -> Begins<'a> {
        let text = from_a_labels_start(text);
        let Some(rest) = text.strip_prefix(self.as_str()) else {
            let may_go_on = goes_on && self.as_str().starts_with(text);
            return if may_go_on {
                Begins::Unclear
            } else {
                Begins::No
            };
        };
        match (self.as_str().chars().next_back(), rest.chars().next()) {
            (Some(last), Some(next)) if in_one_word(last, next) => Begins::No,
            (_, None) if goes_on => Begins::Unclear,
            _ => Begins::With(rest),
        }
    }
}

/// `text` from where a label would begin: behind the spaces and the icons in
/// front of it.
pub(super) fn from_a_labels_start(text: &str) -> &str {
    text.trim_start_matches(|c: char| c.is_whitespace() || c == HudText::ICON)
}

/// Whether `last` and `next` stand in one word or one number, so that a
/// label can't end between them: `Money` isn't what `Moneybags` is about,
/// nor `Top 1` what `Top 10` is.
fn in_one_word(last: char, next: char) -> bool {
    (last.is_alphabetic() && next.is_alphabetic()) || (last.is_numeric() && next.is_numeric())
}

/// Whether a `-` in front of a number reads as its sign somewhere on a line,
/// `before` being what stands right before the `-`: not behind a letter or a
/// digit, as in `Tier-2` and `Lobby 1-5`. The coordinates rule goes by it.
/// Right behind a label it's [`Label::is_parted_by_a_dash`] that says.
pub(super) fn is_a_sign_behind(before: Option<char>) -> bool {
    !before.is_some_and(char::is_alphanumeric)
}

/// Whether a line begins with a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Begins<'a> {
    /// It does, and this follows.
    With(&'a str),
    /// It doesn't.
    No,
    /// Nobody can say: the line is cut before the label's end.
    Unclear,
}

/// How the value behind a label is read.
///
/// Later, once a preset asks for one (the design's list in
/// `docs/design/needs.md`): a **countdown** (`04m 30s` until something) and a
/// **duration** (`12d 4h` played). Until then both are [`Text`](Self::Text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueKind {
    /// An amount of money: digits with separators in groups of three,
    /// decimals and a suffix `k`, `M` or `B`, as [`parse_amount`] reads
    /// them.
    Amount {
        /// Which character the server writes before the decimals. `None`
        /// where nobody said: then only an amount that reads the same either
        /// way, or in one way alone, is certain. `270,30M` is, `1.234` isn't.
        mark: Option<DecimalMark>,
    },
    /// A count: digits, with dots between groups of three if any.
    Count,
    /// Words, as they are.
    Text,
}

/// What reading one value gives.
#[derive(Debug, Clone, PartialEq)]
pub enum ValueRead {
    /// It was read for certain.
    Read {
        /// The value.
        value: Value,
        /// The server's own text of it.
        text: ServerText,
    },
    /// The line is there, and its value can't be read for certain: this is
    /// the server's own text of it, never a guessed number. An icon in it is
    /// a box (`□`), and it's empty where nothing follows the label.
    OwnText(ServerText),
    /// The sidebar has no such line now, or there's no sidebar.
    Missing,
    /// Nobody can say: more than one line begins with the label, the line
    /// reads as coordinates, or the server sent something of it that the bot
    /// couldn't read or keep.
    NotKnown,
}

impl ValueRead {
    /// The most characters of a value's text.
    pub const MAX_CHARS: usize = 64;
}

/// A value that was read for certain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    /// An amount, its suffix worked in: `270,30M` is 270,300,000.
    Amount(f64),
    /// A count.
    Count(u64),
    /// Words: they're the text beside it.
    Words,
}

/// Reads `text`, the whole of it, as `kind` says; `None` if it isn't
/// certainly one.
pub(super) fn value_of(text: &str, kind: ValueKind) -> Option<Value> {
    match kind {
        ValueKind::Amount { mark } => amount(text, mark).map(Value::Amount),
        ValueKind::Count => count(text).map(Value::Count),
        ValueKind::Text => (!text.is_empty()).then_some(Value::Words),
    }
}

/// `text` as an amount, if there's one way to read it.
fn amount(text: &str, mark: Option<DecimalMark>) -> Option<f64> {
    let either = [DecimalMark::Comma, DecimalMark::Point];
    let mut read = either
        .into_iter()
        .filter(|either| mark.is_none_or(|mark| mark == *either))
        .filter_map(|mark| amount_with(text, mark));
    let first = read.next()?;
    // Bit for bit: both ways read the same digits, or they aren't the same.
    read.all(|other| other.to_bits() == first.to_bits())
        .then_some(first)
}

/// `text` as an amount with `mark` before its decimals. No server writes a
/// group of thousands behind a zero, so `0.123` has none.
fn amount_with(text: &str, mark: DecimalMark) -> Option<f64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_grouped = digits.contains(mark.separator());
    if is_grouped && digits.starts_with('0') {
        return None;
    }
    parse_amount(text, mark)
}

/// `text` as a count: digits, with a dot between groups of three if any.
fn count(text: &str) -> Option<u64> {
    // The amounts' reader says whether the groups are right and the number
    // isn't too long; a dot is its thousands separator here. What's no count
    // of all it reads (decimals, a suffix, a sign) is no whole number below.
    amount_with(text, DecimalMark::Comma)?;
    text.replace('.', "").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::amount::find_amount;
    use proptest::prelude::*;
    use rstest::rstest;

    const ANY: ValueKind = ValueKind::Amount { mark: None };
    const COMMA: ValueKind = ValueKind::Amount {
        mark: Some(DecimalMark::Comma),
    };
    const POINT: ValueKind = ValueKind::Amount {
        mark: Some(DecimalMark::Point),
    };

    #[rstest]
    #[case::a_word("Money", "Money")]
    #[case::spaces_around("  Money ", "Money")]
    #[case::two_words("Play time", "Play time")]
    #[case::a_colon("Money:", "Money:")]
    #[case::other_letters("Guthaben \u{20AC}", "Guthaben \u{20AC}")]
    fn a_label_is_kept_without_the_spaces_around_it(#[case] text: &str, #[case] label: &str) {
        assert_eq!(Label::try_new(text).unwrap().as_str(), label);
    }

    #[rstest]
    #[case::nothing("", LabelError::Empty)]
    #[case::spaces("  ", LabelError::Empty)]
    #[case::too_long("123456789012345678901234567890123", LabelError::TooLong)]
    #[case::a_formatting_code("\u{A7}6Money", LabelError::NotPlain)]
    #[case::an_icon("\u{E123} Money", LabelError::NotPlain)]
    #[case::a_line_break("Mon\ney", LabelError::NotPlain)]
    #[case::an_invisible_character("Mon\u{200B}ey", LabelError::NotPlain)]
    fn a_text_no_line_can_begin_with_is_no_label(#[case] text: &str, #[case] error: LabelError) {
        assert_eq!(Label::try_new(text), Err(error));
    }

    #[test]
    fn a_label_may_be_as_long_as_its_bound() {
        let text = "\u{E4}".repeat(Label::MAX_CHARS);

        assert_eq!(Label::try_new(&text).unwrap().as_str(), text);
    }

    #[rstest]
    #[case::empty(LabelError::Empty, "a label can't be empty")]
    #[case::too_long(LabelError::TooLong, "a label has at most 32 characters")]
    #[case::not_plain(
        LabelError::NotPlain,
        "a label can't hold formatting codes, icons or invisible characters"
    )]
    fn errors_have_fixed_messages(#[case] error: LabelError, #[case] message: &str) {
        assert_eq!(error.to_string(), message);
    }

    #[rstest]
    #[case::at_the_start("Money 5M", Begins::With(" 5M"))]
    #[case::behind_spaces_and_icons("  \u{E000}\u{E000} Money 5M ", Begins::With(" 5M "))]
    #[case::nothing_behind("Money", Begins::With(""))]
    #[case::a_colon_behind("Money: 5M", Begins::With(": 5M"))]
    #[case::a_number_right_behind("Money5M", Begins::With("5M"))]
    #[case::an_icon_right_behind("Money\u{E000}5M", Begins::With("\u{E000}5M"))]
    #[case::another_word("Stars 5", Begins::No)]
    #[case::not_at_the_start("Your Money 5M", Begins::No)]
    #[case::a_longer_word("Moneybags 5M", Begins::No)]
    #[case::other_capitals("MONEY 5M", Begins::No)]
    #[case::only_a_part_of_it("Mon", Begins::No)]
    #[case::nothing("", Begins::No)]
    fn a_line_begins_with_a_label_as_whole_words(#[case] line: &str, #[case] begins: Begins<'_>) {
        assert_eq!(Label::try_new("Money").unwrap().begins(line, false), begins);
    }

    /// A label that ends in a digit isn't the start of a longer number.
    #[test]
    fn a_label_never_ends_inside_a_number() {
        let label = Label::try_new("Top 1").unwrap();

        assert_eq!(label.begins("Top 1 500", false), Begins::With(" 500"));
        assert_eq!(label.begins("Top 10 500", false), Begins::No);
    }

    /// Whether a script's `number(text)` takes the dash behind `before` for a
    /// sign ([`find_amount`]).
    fn is_a_sign_to_a_script(before: char) -> bool {
        find_amount(&format!("{before}-5"), DecimalMark::Point) == Some(-5.0)
    }

    /// Over ASCII it's what a script's goes by. Any other letter counts here
    /// too: the scripts' leaves them out for the languages that write no space
    /// between words.
    #[test]
    fn a_dash_in_a_line_is_a_sign_where_it_is_one_to_a_script() {
        for before in ' '..='~' {
            let is_sign = is_a_sign_to_a_script(before);

            assert_eq!(is_a_sign_behind(Some(before)), is_sign, "{before:?}");
        }
        assert!(is_a_sign_behind(None));
        assert!(!is_a_sign_behind(Some('\u{FC}')));
    }

    /// Right behind a label a sign needs more than a script asks for: a script
    /// takes the dash for one behind every ASCII sign, this one behind `:` and
    /// `=` alone. Behind a letter or a digit it's one to neither.
    #[test]
    fn a_dash_right_behind_a_label_is_a_sign_only_behind_a_colon_or_an_equals_sign() {
        for last in ('!'..='~').chain(['\u{20AC}', '\u{2605}', '\u{FC}']) {
            let label = Label::try_new(&format!("Money {last}")).unwrap();
            let is_sign = matches!(last, ':' | '=');

            assert_eq!(label.is_parted_by_a_dash("-5"), !is_sign, "{last:?}");
            assert!(!label.is_parted_by_a_dash(" -5"), "{last:?}");
            if last.is_ascii() {
                let is_a_scripts = !last.is_ascii_alphanumeric();
                assert_eq!(is_a_sign_to_a_script(last), is_a_scripts, "{last:?}");
            }
        }
    }

    #[rstest]
    #[case::before_the_label("   ", Begins::Unclear)]
    #[case::inside_the_label("  Mon", Begins::Unclear)]
    #[case::right_behind_the_label("Money", Begins::Unclear)]
    #[case::in_the_value("Money 1", Begins::With(" 1"))]
    #[case::in_another_word("Star", Begins::No)]
    fn a_cut_line_says_no_more_than_is_known(#[case] line: &str, #[case] begins: Begins<'_>) {
        assert_eq!(Label::try_new("Money").unwrap().begins(line, true), begins);
    }

    #[rstest]
    // The user's server: a decimal comma and a suffix.
    #[case::a_decimal_comma(ANY, "270,30M", Some(270_300_000.0))]
    #[case::a_decimal_point(ANY, "270.30M", Some(270_300_000.0))]
    #[case::digits(ANY, "950", Some(950.0))]
    #[case::a_small_suffix(ANY, "12k", Some(12_000.0))]
    #[case::a_large_suffix(ANY, "1,5B", Some(1_500_000_000.0))]
    #[case::both_marks(ANY, "1.234,56", Some(1234.56))]
    #[case::both_marks_the_other_way(ANY, "1,234.56", Some(1234.56))]
    #[case::two_groups(ANY, "1.234.567", Some(1_234_567.0))]
    #[case::a_group_never_begins_with_zero(ANY, "0.123", Some(0.123))]
    #[case::below_zero(ANY, "-12,5", Some(-12.5))]
    // One group of three after one mark: thousands, or three decimals?
    #[case::a_group_or_decimals(ANY, "1.234", None)]
    #[case::a_group_or_decimals_with_a_comma(ANY, "1,234", None)]
    #[case::a_group_or_decimals_with_a_suffix(ANY, "1.234M", None)]
    // A preset that knows its server's mark.
    #[case::a_thousands_dot(COMMA, "1.234", Some(1234.0))]
    #[case::three_decimals(POINT, "1.234", Some(1.234))]
    #[case::the_other_mark(COMMA, "270.30M", None)]
    #[case::a_group_that_begins_with_zero(COMMA, "0.123", None)]
    // Not an amount, the whole of it.
    #[case::another_suffix(ANY, "5T", None)]
    #[case::a_suffix_apart(ANY, "5 M", None)]
    #[case::a_currency(ANY, "$5", None)]
    #[case::two_numbers(ANY, "12/40", None)]
    #[case::a_word(ANY, "loading", None)]
    #[case::other_digits(ANY, "\u{FF11}\u{FF12}", None)]
    #[case::nothing(ANY, "", None)]
    #[case::too_many_digits(ANY, "1234567890123456", None)]
    fn an_amount_is_read_only_for_certain(
        #[case] kind: ValueKind,
        #[case] text: &str,
        #[case] amount: Option<f64>,
    ) {
        assert_eq!(value_of(text, kind), amount.map(Value::Amount));
    }

    #[rstest]
    #[case::digits("12", Some(12))]
    #[case::zero("0", Some(0))]
    #[case::a_thousands_dot("1.234", Some(1234))]
    #[case::two_groups("1.234.567", Some(1_234_567))]
    #[case::not_in_threes("12.34", None)]
    #[case::a_group_that_begins_with_zero("0.123", None)]
    #[case::a_comma("1,234", None)]
    #[case::a_suffix("12k", None)]
    #[case::a_unit("45ms", None)]
    #[case::a_sign("-5", None)]
    #[case::of_a_whole("12/40", None)]
    #[case::a_point_alone(".", None)]
    #[case::nothing("", None)]
    #[case::too_many_digits("1234567890123456", None)]
    fn a_count_is_digits_with_thousands_dots(#[case] text: &str, #[case] count: Option<u64>) {
        assert_eq!(value_of(text, ValueKind::Count), count.map(Value::Count));
    }

    #[rstest]
    #[case::words("Knight", Some(Value::Words))]
    #[case::nothing("", None)]
    fn words_are_what_they_are(#[case] text: &str, #[case] value: Option<Value>) {
        assert_eq!(value_of(text, ValueKind::Text), value);
    }

    /// `whole` in groups of three, with `separator` between them.
    fn grouped(whole: u64, separator: char) -> String {
        let digits = whole.to_string();
        let mut text = String::new();
        for (at, digit) in digits.chars().enumerate() {
            if at > 0 && (digits.len() - at).is_multiple_of(3) {
                text.push(separator);
            }
            text.push(digit);
        }
        text
    }

    proptest! {
        /// Whatever mark a server writes, and whether or not a preset knows
        /// it: a number that's read is the number that was written.
        #[test]
        fn a_number_is_the_servers_or_none(
            whole in 0..1_000_000_000_u64,
            decimals in proptest::option::of("[0-9]{1,3}"),
            groups in any::<bool>(),
            mark in prop::sample::select(vec![DecimalMark::Comma, DecimalMark::Point]),
            known in any::<bool>(),
        ) {
            let mut text = if groups { grouped(whole, mark.separator()) } else { whole.to_string() };
            let mut plain = whole.to_string();
            if let Some(decimals) = &decimals {
                text.push(mark.mark());
                text.push_str(decimals);
                plain = format!("{plain}.{decimals}");
            }
            let written: f64 = plain.parse().unwrap();

            let read = value_of(&text, ValueKind::Amount { mark: known.then_some(mark) });

            prop_assert!(read.is_none() || read == Some(Value::Amount(written)), "{text}: {read:?}");
            prop_assert!(!known || read.is_some(), "{text} is certain");

            let read = value_of(&grouped(whole, '.'), ValueKind::Count);
            prop_assert_eq!(read, Some(Value::Count(whole)));
        }

        #[test]
        fn any_text_has_an_answer(text in ".{0,40}", label in ".{0,40}") {
            for kind in [ANY, COMMA, POINT, ValueKind::Count, ValueKind::Text] {
                let _ = value_of(&text, kind);
            }
            if let Ok(label) = Label::try_new(&label) {
                prop_assert!(label.as_str().chars().count() <= Label::MAX_CHARS);
                for goes_on in [false, true] {
                    let _ = label.begins(&text, goes_on);
                }
            }
        }
    }
}
