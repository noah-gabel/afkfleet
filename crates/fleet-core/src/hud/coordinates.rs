//! Whether a line reads as coordinates: such a line is never given out, not
//! even as text, since it tells where a base is.
//!
//! The rule is wide on purpose. A line that's held back by mistake costs a
//! value; one that's given out by mistake can't be taken back.

use super::text::HudText;
use crate::script::amount::{DecimalMark, parse_amount};

/// Words that stand for coordinates: with any number on the line.
const COORDINATES: [&str; 14] = [
    "coord",
    "coords",
    "coordinate",
    "coordinates",
    "coordenada",
    "coordenadas",
    "coordonnée",
    "coordonnées",
    "koord",
    "koords",
    "koordinate",
    "koordinaten",
    "xyz",
    "xz",
];

/// Words for a place, which can also be one in a queue: with two numbers.
const PLACES: [&str; 6] = ["loc", "location", "ort", "pos", "position", "standort"];

/// Whether `line`, a line's text with its icons marked, reads as coordinates
/// to a person. An icon counts as a bar, and capitals and small capitals as
/// small letters. It does when it has one of these:
///
/// 1. **an axis and its number:** `X: 100`, `y 64`, `z=-200`. Written as one
///    word, or the number first (`x100`, `100x`), it takes two different
///    axes: `x2` alone is a boost, and `3 x 5` a product;
/// 2. **a word for coordinates** (`coords`, `Koordinaten`, `XYZ`, …) and a
///    number, or a word for a place (`position`, `pos`, …) and two;
/// 3. **numbers in a row,** with nothing between them but spaces, commas,
///    semicolons, slashes, bars or dashes: three of them, or two of which one
///    is below zero, or two that aren't divided by a slash, a bar or a dash
///    (`12/40` is a count of a whole).
///
/// A number written with separators is one number while some server would
/// write one so: `1,234,567` is, `100,64,200` isn't. A date, a clock's time
/// and a version are no numbers in a row (`29.12.2026`, `12:30`, `26.4.1`),
/// nor are numbers with a unit (`4m 30s`).
pub(super) fn reads_as_coordinates(line: &str) -> bool {
    let tokens = tokens(line);
    names_axes(&tokens) || names_a_place(&tokens) || has_numbers_in_a_row(&tokens)
}

/// A part of a line. Spaces only stand between them.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    /// Letters, in small ones.
    Word(String),
    /// A number.
    Number {
        /// Whether it's below zero.
        negative: bool,
        /// Whether a letter stands right before it.
        behind_letter: bool,
        /// Whether a letter stands right behind it.
        before_letter: bool,
    },
    /// Any other character.
    Mark(char),
}

impl Token {
    /// A number that is no part of a word and has no unit.
    const fn is_plain_number(&self) -> bool {
        matches!(
            self,
            Self::Number {
                behind_letter: false,
                before_letter: false,
                ..
            }
        )
    }
}

fn tokens(line: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut before = None;
    let mut chars = line.chars().map(folded).peekable();
    while let Some(c) = chars.next() {
        let next = chars.peek().copied();
        if c.is_alphabetic() {
            let mut word = String::from(c);
            while let Some(letter) = chars.next_if(|c| c.is_alphabetic()) {
                word.push(letter);
            }
            before = word.chars().next_back();
            tokens.push(Token::Word(word));
            continue;
        }
        let is_sign = c == '-'
            && next.is_some_and(char::is_numeric)
            && !before.is_some_and(char::is_alphanumeric);
        if c.is_numeric() || is_sign {
            let mut digits = String::new();
            if !is_sign {
                digits.push(c);
            }
            while let Some(c) = chars.peek().copied() {
                let goes_on = c.is_numeric() || {
                    // A separator is one between two digits.
                    let mut rest = chars.clone();
                    rest.next();
                    matches!(c, '.' | ',') && rest.next().is_some_and(char::is_numeric)
                };
                if !goes_on {
                    break;
                }
                digits.push(c);
                chars.next();
            }
            let behind_letter = before.is_some_and(char::is_alphabetic);
            let before_letter = chars.peek().is_some_and(|c| c.is_alphabetic());
            push_numbers(
                &digits,
                is_sign,
                (behind_letter, before_letter),
                &mut tokens,
            );
            before = digits.chars().next_back();
            continue;
        }
        if !c.is_whitespace() {
            tokens.push(Token::Mark(c));
        }
        before = Some(c);
    }
    tokens
}

/// The number or numbers that `digits`, digits with dots and commas between
/// them, are.
fn push_numbers(
    digits: &str,
    negative: bool,
    (behind_letter, before_letter): (bool, bool),
    tokens: &mut Vec<Token>,
) {
    let marks = digits.chars().filter(|c| matches!(c, '.' | ',')).count();
    let is_one = marks <= 1
        || [DecimalMark::Comma, DecimalMark::Point]
            .into_iter()
            .any(|mark| parse_amount(digits, mark).is_some());
    let number = |negative| Token::Number {
        negative,
        behind_letter,
        before_letter,
    };
    if is_one {
        tokens.push(number(negative));
    } else if digits.contains(',') {
        for (at, _) in digits.split(',').enumerate() {
            if at > 0 {
                tokens.push(Token::Mark(','));
            }
            tokens.push(number(negative && at == 0));
        }
    } else {
        // A date, a version or an address.
        tokens.push(Token::Mark('.'));
    }
}

/// Rule 1: an axis and its number.
fn names_axes(tokens: &[Token]) -> bool {
    let mut named = [false; 3];
    for (at, token) in tokens.iter().enumerate() {
        let Token::Word(word) = token else { continue };
        let Some(axis) = ["x", "y", "z"].iter().position(|axis| axis == word) else {
            continue;
        };
        let behind = tokens
            .iter()
            .skip(at + 1)
            .find(|token| !matches!(token, Token::Mark(':' | '=' | '-' | '|')));
        let is_behind_a_number = at
            .checked_sub(1)
            .and_then(|at| tokens.get(at))
            .is_some_and(|token| matches!(token, Token::Number { .. }));
        if let Some(Token::Number { behind_letter, .. }) = behind {
            if !behind_letter && !is_behind_a_number {
                return true;
            }
        } else if !is_behind_a_number {
            continue;
        }
        if let Some(named) = named.get_mut(axis) {
            *named = true;
        }
    }
    named.iter().filter(|named| **named).count() >= 2
}

/// Rule 2: a word for coordinates or for a place, and its numbers.
fn names_a_place(tokens: &[Token]) -> bool {
    let has = |words: &[&str]| {
        tokens
            .iter()
            .any(|token| matches!(token, Token::Word(word) if words.contains(&word.as_str())))
    };
    let numbers = tokens
        .iter()
        .filter(|token| matches!(token, Token::Number { .. }))
        .count();
    (numbers >= 1 && has(&COORDINATES)) || (numbers >= 2 && has(&PLACES))
}

/// Rule 3: numbers in a row.
fn has_numbers_in_a_row(tokens: &[Token]) -> bool {
    /// How many there are, whether one is below zero, and whether each two
    /// are divided as a part and its whole are.
    #[derive(Clone, Copy)]
    struct Row {
        numbers: usize,
        below_zero: bool,
        parted: bool,
    }
    const NONE: Row = Row {
        numbers: 0,
        below_zero: false,
        parted: true,
    };
    let mut row = NONE;
    let mut divided = false;
    for token in tokens {
        match token {
            Token::Number { negative, .. } if token.is_plain_number() => {
                row = Row {
                    numbers: row.numbers + 1,
                    below_zero: row.below_zero || *negative,
                    parted: row.parted && (row.numbers == 0 || divided),
                };
                divided = false;
                if row.numbers >= 3 || (row.numbers == 2 && (row.below_zero || !row.parted)) {
                    return true;
                }
            }
            Token::Mark('/' | '|' | '-') => divided = true,
            Token::Mark(',' | ';') => row.parted = false,
            _ => {
                row = NONE;
                divided = false;
            }
        }
    }
    false
}

/// `c` as these rules compare it: a letter as its plain small one, also from
/// the small capitals and the wide letters servers write with; a dash or
/// minus as `-`; an icon as a bar, since it may be drawn as anything that
/// divides.
fn folded(c: char) -> char {
    let plain = match c {
        HudText::ICON => '|',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        '\u{FF01}'..='\u{FF5E}' => u32::from(c)
            .checked_sub(0xFEE0)
            .and_then(char::from_u32)
            .unwrap_or(c),
        '\u{1D00}' => 'a',
        '\u{1D04}' => 'c',
        '\u{1D05}' => 'd',
        '\u{1D07}' => 'e',
        '\u{026A}' => 'i',
        '\u{1D0B}' => 'k',
        '\u{029F}' => 'l',
        '\u{0274}' => 'n',
        '\u{1D0F}' => 'o',
        '\u{1D18}' => 'p',
        '\u{0280}' => 'r',
        '\u{A731}' => 's',
        '\u{1D1B}' => 't',
        '\u{028F}' => 'y',
        '\u{1D22}' => 'z',
        other => other,
    };
    plain.to_lowercase().next().unwrap_or(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    #[rstest]
    // An axis beside a number, alone on its line or not.
    #[case::three_axes("X: 100 Y: 64 Z: -200")]
    #[case::one_axis("X: 100")]
    #[case::lower_case("y 64")]
    #[case::an_equals_sign("z=-200")]
    #[case::glued_axes("x100 z200")]
    #[case::numbers_before_their_axes("100x 64y 200z")]
    #[case::small_capitals("\u{28F}: 64")]
    #[case::fullwidth_letters("\u{FF38}: 100")]
    #[case::an_axis_behind_an_icon("\u{E000}X 100")]
    #[case::an_icon_behind_an_axis("Y: \u{E000} 64")]
    // A word for coordinates.
    #[case::a_word_and_two_numbers("Coords 100/200")]
    #[case::a_german_word("Koordinaten: 100")]
    #[case::a_word_in_small_capitals("\u{1D04}\u{1D0F}\u{1D0F}\u{280}\u{1D05}s 100/200")]
    #[case::the_axes_as_one_word("XYZ: 100 / 64 / 200")]
    #[case::a_place_and_two_numbers("Position 100/200")]
    // Numbers in a row.
    #[case::commas("Base 100, 64, 200")]
    #[case::spaces("Base 100 64 200")]
    #[case::slashes("Base 100 / 64 / 200")]
    #[case::brackets("Base (100, 64, 200)")]
    #[case::commas_without_spaces("Base 100,64,200")]
    #[case::decimals("Base 100.5 64.0 -200.123456")]
    #[case::two_of_them("Base 1234, 5678")]
    #[case::two_with_a_space("Base 1234 5678")]
    #[case::one_below_zero("Base 12/-40")]
    #[case::icons_between("Base 100\u{E000}64\u{E000}200")]
    fn coordinates_are_recognized(#[case] line: &str) {
        assert!(reads_as_coordinates(line));
    }

    #[rstest]
    #[case::nothing("")]
    #[case::a_word("Money")]
    #[case::an_amount("Money 270,30M")]
    #[case::a_grouped_amount("Money 1.234.567,89")]
    #[case::a_grouped_amount_with_commas("Money 1,234,567")]
    #[case::a_count("Stars 12")]
    #[case::a_count_below_zero("Karma -5")]
    #[case::a_count_of_a_whole("Online 12/40")]
    #[case::a_count_of_a_whole_apart("Online 12 / 40")]
    #[case::a_play_time("Play time 12d 4h")]
    #[case::a_countdown("Event 04m 30s")]
    #[case::a_ping("Ping 45ms")]
    #[case::a_clock("Time 12:30")]
    #[case::a_date("29.12.2026")]
    #[case::a_version("Paper 26.4.1")]
    #[case::a_boost("Booster x2")]
    #[case::a_product("Keys 3 x 5")]
    #[case::a_value_on_each_side_of_an_icon("Kills 12\u{E000}5")]
    #[case::a_number_in_a_word("Tier-2 Miner")]
    #[case::a_number_behind_one_in_a_word("Lobby5 12")]
    #[case::a_place_in_a_queue("Position 12")]
    #[case::an_axis_without_a_number("Generation X")]
    fn other_lines_are_not(#[case] line: &str) {
        assert!(!reads_as_coordinates(line));
    }

    proptest! {
        /// However a server words it: three whole numbers with one of these
        /// between them, with anything in front.
        #[test]
        fn three_numbers_in_a_row_are_coordinates(
            label in "[A-Za-z:]{0,12}",
            (x, y, z) in (-30_000_000..30_000_000_i32, -64..320_i32, -30_000_000..30_000_000_i32),
            between in prop::sample::select(vec![" ", ", ", " / ", "/", "; ", " | "]),
        ) {
            let line = format!("{label} {x}{between}{y}{between}{z}");
            prop_assert!(reads_as_coordinates(&line));
        }

        #[test]
        fn any_line_has_an_answer(line in ".{0,80}") {
            let marked: String = line
                .chars()
                .map(|c| if c == 'i' { HudText::ICON } else { c })
                .collect();
            let _ = reads_as_coordinates(&marked);
        }
    }
}
