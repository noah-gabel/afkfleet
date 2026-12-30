//! Whether a line reads as coordinates: such a line is never given out, not
//! even as text, since it tells where a base is.
//!
//! The rule is wide on purpose. A line that's held back by mistake costs a
//! text; one that's given out by mistake can't be taken back. And it seldom
//! costs more than a text: where a line has two numbers behind its label,
//! neither is read for certain anyway.
//!
//! **What that costs.** These are written as a place is too, and are held
//! back:
//! - **an amount with spaces between its groups** (`Money 1 234 567`): such a
//!   server's amounts can't be read from 1,000 up;
//! - an amount without groups that has three decimals from 1,000 up
//!   (`1234.567`), four behind three digits or more (`123.4567`), or more than
//!   four (`0.00012`), unless a suffix or a currency stands right beside it;
//!   one in groups of two (`12,34,567`), and one of 16 digits or more in
//!   groups;
//! - a label that ends in a number, and its value (`Top 1 500`,
//!   `Rank 3 1200`);
//! - two values with only a mark or an icon between them where the first is
//!   above the second (kills and deaths, `12/5`), or with any other mark: one
//!   in brackets (`Level 12 (45)`), a value and its change
//!   (`Money 5.000 -200`), a result (`3:1`);
//! - three numbers with any marks (`TPS 20.0, 19.8, 20.0`,
//!   `Online 12 / 40 / 100`, `16x16x16`);
//! - each of these too where the first number ends a word (`Level5 (45)`,
//!   `x2, 500`), but for a space or a colon behind it (`Lobby5 12`,
//!   `Top1: 500`);
//! - a boost or a number of items with a space (`Booster x 2`; `x2` is let
//!   through), and a place in a queue with its length (`Position 12/40`);
//! - two letters of the compass with a number each (`S 12 E 4`), and a name
//!   that ends in an axis's letter, with a number behind it (`Rank X 500`);
//! - a date without all of its year (`29/12/26`, `29/12`), a version with a
//!   number above 99 (`1.21.124`), a time from 100 hours up (`123:45:10`),
//!   years alone (`2y`), weeks and seconds alone (`2w 10s`), opening hours
//!   (`18:00-20:00`), and an address with its port.
//!
//! **What it can't tell.** A place that's written as something servers show
//! far more often is let through:
//! - `1234/5678` as a count of a whole, also with a bar or an icon for the
//!   slash, `1234-5678` as a range, `100x200` as a product;
//! - `100,200`, `12,34` and `1234,56` as one number with decimals, as
//!   `270,30` is, and with a dot for the comma as well;
//! - `10:20:30` as a clock's time, `10.64.20` as a version, `100,120,200` as
//!   one number in groups;
//! - `X100` as a boost, one direction alone (`N 100`), and numbers with a unit
//!   or a word between them (`100m 64m`);
//! - `64Y 100W 200S`, two directions behind a height, as years, weeks and
//!   seconds;
//! - `Base1234:5678` as a label that ends in a number, and its value;
//! - axes in letters that `folded` doesn't know, such as Unicode's
//!   mathematical bold ones.

use super::reader::is_a_sign_behind;
use super::text::HudText;
use crate::script::amount::{DecimalMark, parse_amount};

/// Words that stand for coordinates: with any number on the line.
const COORDINATES: [&str; 15] = [
    "coord",
    "coords",
    "cords",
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

/// The compass, English and German, each word with the axis it goes along.
const DIRECTIONS: [(&str, Axis); 25] = [
    ("n", Axis::Z),
    ("north", Axis::Z),
    ("nord", Axis::Z),
    ("norden", Axis::Z),
    ("nördlich", Axis::Z),
    ("noerdlich", Axis::Z),
    ("s", Axis::Z),
    ("south", Axis::Z),
    ("süd", Axis::Z),
    ("süden", Axis::Z),
    ("südlich", Axis::Z),
    ("sued", Axis::Z),
    ("sueden", Axis::Z),
    ("suedlich", Axis::Z),
    ("e", Axis::X),
    ("east", Axis::X),
    ("o", Axis::X),
    ("ost", Axis::X),
    ("osten", Axis::X),
    ("östlich", Axis::X),
    ("oestlich", Axis::X),
    ("w", Axis::X),
    ("west", Axis::X),
    ("westen", Axis::X),
    ("westlich", Axis::X),
];

/// The units a duration is written in, the longest first. An `m` may be a
/// month or a minute.
const UNITS: [&[&str]; 8] = [
    &["y", "yr", "j"],
    &["mo", "m"],
    &["w"],
    &["d", "t"],
    &["h", "std"],
    &["m", "min"],
    &["s", "sec", "sek"],
    &["ms"],
];

/// Whether `line`, a line's text with its icons marked, reads as coordinates
/// to a person. An icon counts as a bar, and capitals and small capitals as
/// small letters. It does when it has one of these:
///
/// 1. **an axis and its number:** `X: 100`, `y 64`, `z=-200`, whatever marks
///    stand between the two. `y` and `z` also as one word with it (`Y64`,
///    `64y`); `x100` and `100x` take a second axis, since `x2` alone is a
///    boost and `3 x 5` a product. **Or two directions,** one along each axis,
///    and a number at each: `N 100 W 200`;
/// 2. **a word for coordinates** (`coords`, `Koordinaten`, `XYZ`, …) and a
///    number, or a word for a place (`position`, `pos`, …) and two;
/// 3. **numbers in a row,** with nothing between them but spaces and marks,
///    whatever marks they are: three of them, or two. Two are let through
///    where one mark says what else they are and neither is below zero: a
///    count of a whole or a range (`12/40`, `12 | 40`, `1-5`, and an icon may
///    be drawn as any of these marks), unless the first is above the second,
///    and a product (`3 x 5`). The first may end a word (`Base100/64/200`).
///
/// A number written with separators is one number while some server would
/// write one so: `1,234,567` and `270,30` are, `100,64,200` and `1234,5678`
/// aren't. No numbers in a row are a date with its whole year (`29.12.2026`,
/// `29/12/2026`, `2026-12-29`), a clock's time (`12:30`, `12:30:45`), a
/// version and an address (`26.4.1`, `192.0.2.10`); nor are numbers with a
/// unit (`4m 30s`, `45%`, `$5`, `#3`). Such a duration's `y` is no axis
/// (`1y 20d`).
pub(super) fn reads_as_coordinates(line: &str) -> bool {
    let tokens = tokens(line);
    names_axes(&tokens) || names_a_place(&tokens) || has_numbers_in_a_row(&tokens)
}

/// A part of a line. Spaces only stand between them.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    /// Letters, in small ones.
    Word(String),
    Number(Number),
    /// A date, a clock's time, a version or an address.
    Dated,
    /// Any other character.
    Mark(char),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Number {
    /// How large it is, its sign aside; `None` where nobody can say.
    size: Option<f64>,
    is_negative: bool,
    /// What stands right before it.
    before: Beside,
    /// What stands right behind it.
    behind: Beside,
}

/// What stands right beside a number, with no space between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beside {
    /// Nothing that says what the number counts.
    Nothing,
    Letter,
    /// A sign that says what it counts: `45%`, `$5`, `#3`.
    Unit,
}

impl Beside {
    /// `next` stands beside the number, and `other` on the far side of it. A
    /// sign with a number there too only divides the two.
    fn of(next: Option<char>, other: Option<char>) -> Self {
        match next {
            Some(c) if c.is_alphabetic() => Self::Letter,
            Some('%' | '$' | '€' | '£' | '¥' | '#') if !other.is_some_and(char::is_numeric) => {
                Self::Unit
            }
            _ => Self::Nothing,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
    Z,
}

fn tokens(line: &str) -> Vec<Token> {
    let line: String = line.chars().map(folded).collect();
    let mut tokens = Vec::new();
    // The character before this one, and the one before that.
    let mut before: (Option<char>, Option<char>) = (None, None);
    let mut rest = line.as_str();
    while let Some(c) = rest.chars().next() {
        let next = rest.chars().nth(1);
        // A minus right behind an `x` is the next number's: `100x-200`.
        let is_behind_an_x = matches!(tokens.last(), Some(Token::Word(word)) if word == "x");
        let is_sign = c == '-'
            && next.is_some_and(char::is_numeric)
            && (is_a_sign_behind(before.0) || is_behind_an_x);
        let len = if c.is_alphabetic() {
            let word = starting_with(rest, char::is_alphabetic);
            tokens.push(Token::Word(word.to_owned()));
            word.len()
        } else if c.is_numeric() || is_sign {
            let run = numbers_and_marks(rest);
            let behind = rest.get(run.len()..).unwrap_or_default();
            push_run(run, before, behind, &mut tokens);
            run.len()
        } else {
            if !c.is_whitespace() {
                tokens.push(Token::Mark(c));
            }
            c.len_utf8()
        };
        let (taken, left) = rest.split_at_checked(len).unwrap_or((rest, ""));
        let mut taken = taken.chars().rev();
        before = (taken.next(), taken.next().or(before.0));
        rest = left;
    }
    tokens
}

/// What `text` starts with as long as `goes_on` says so.
fn starting_with(text: &str, goes_on: impl Fn(char) -> bool) -> &str {
    let len = text.find(|c| !goes_on(c)).unwrap_or(text.len());
    text.get(..len).unwrap_or_default()
}

/// What `text` starts with of numbers and the marks a date, a time, a version
/// or a number is written with, up to the last number.
fn numbers_and_marks(text: &str) -> &str {
    starting_with(text, |c| {
        c.is_numeric() || matches!(c, '.' | ',' | ':' | '/' | '-')
    })
    .trim_end_matches(|c: char| !c.is_numeric())
}

/// Puts `run`, numbers with marks between them, behind `tokens`. `before` are
/// the last two characters in front of it, the nearer first, and `behind` is
/// what follows it. A `-` it begins with is a sign.
fn push_run(
    run: &str,
    before: (Option<char>, Option<char>),
    behind: &str,
    tokens: &mut Vec<Token>,
) {
    if is_dated(run) {
        tokens.push(Token::Dated);
        return;
    }
    let first = tokens.len();
    let digits = run.strip_prefix('-').unwrap_or(run);
    let mut rest = digits;
    while let Some(c) = rest.chars().next() {
        let numbers = one_or_more_numbers(rest);
        let len = if numbers.is_empty() {
            // A sign among them is one more mark, and two marks part no count
            // and no range.
            tokens.push(Token::Mark(c));
            c.len_utf8()
        } else {
            push_numbers(numbers, tokens);
            numbers.len()
        };
        rest = rest.get(len..).unwrap_or_default();
    }
    if let Some(Token::Number(number)) = tokens.get_mut(first) {
        number.is_negative = digits.len() < run.len();
        number.before = match Beside::of(before.0, before.1) {
            // The minus stands between the two: `x-200`.
            Beside::Letter if number.is_negative => Beside::Nothing,
            beside => beside,
        };
    }
    if let Some(Token::Number(number)) = tokens.last_mut() {
        let mut behind = behind.chars();
        number.behind = Beside::of(behind.next(), behind.next());
    }
}

/// What `text` starts with of digits, and of dots and commas that stand
/// alone between two of them. Nothing where two of these come first; one that
/// comes first goes with the digit behind it, as in the `,5` that's left of
/// `100,,5`.
fn one_or_more_numbers(text: &str) -> &str {
    let digits_and_marks = starting_with(text, |c| c.is_numeric() || matches!(c, '.' | ','));
    let ends = |two: &str| digits_and_marks.find(two).unwrap_or(digits_and_marks.len());
    let len = ["..", ".,", ",.", ",,"].into_iter().map(ends).min();
    (digits_and_marks.get(..len.unwrap_or_default()))
        .unwrap_or_default()
        .trim_end_matches(['.', ','])
}

/// The number or numbers that `digits`, digits with dots and commas between
/// them, are.
fn push_numbers(digits: &str, tokens: &mut Vec<Token>) {
    let mut marks = digits.chars().filter(|c| matches!(c, '.' | ','));
    let between = match (marks.next(), marks.next()) {
        (None, _) => None,
        (Some(mark), None) => Some(mark).filter(|&mark| are_two_numbers(digits, mark)),
        _ if size(digits).is_some() => None,
        _ if digits.contains(',') => Some(','),
        _ => Some('.'),
    };
    for (at, digits) in digits.split(|c| Some(c) == between).enumerate() {
        tokens.extend(between.filter(|_| at > 0).map(Token::Mark));
        tokens.push(Token::Number(Number {
            size: size(digits),
            is_negative: false,
            before: Beside::Nothing,
            behind: Beside::Nothing,
        }));
    }
}

/// Whether `digits`, with one `mark` among them, are two numbers and no
/// amount: a server prints one with few decimals, and fewer the larger it is.
/// One from 1,000 up with three of them would have its thousands in groups.
fn are_two_numbers(digits: &str, mark: char) -> bool {
    digits.split_once(mark).is_some_and(|(first, second)| {
        let lens = (first.chars().count(), second.chars().count());
        matches!(lens, (1.., 5..) | (3.., 4) | (4.., 3))
    })
}

/// How large the number `digits` is, as a count is written: a dot or a comma
/// with three digits behind it divides thousands where it may.
fn size(digits: &str) -> Option<f64> {
    [DecimalMark::Comma, DecimalMark::Point]
        .into_iter()
        .filter_map(|mark| parse_amount(digits, mark))
        .reduce(f64::max)
}

/// Whether `run` is a date, a clock's time, a version or an address.
fn is_dated(run: &str) -> bool {
    /// The numbers of `run` between its `marks`, each with how many digits it
    /// has; `None` if there's anything else in it.
    fn parts(run: &str, mark: char) -> Option<Vec<(usize, u32)>> {
        run.split(mark)
            .map(|part| {
                let is_number = part.bytes().all(|byte| byte.is_ascii_digit());
                let number = part.parse().ok().filter(|_| is_number)?;
                Some((part.len(), number))
            })
            .collect()
    }
    let is_clock = matches!(
        parts(run, ':').as_deref(),
        Some([(1..=2, _), rest @ ..])
            if (1..=3).contains(&rest.len())
                && rest.iter().all(|part| matches!(part, (2, 0..=59)))
    );
    let is_date = ['.', '/', '-'].into_iter().any(|mark| {
        matches!(
            parts(run, mark).as_deref(),
            Some(
                [(1..=2, 1..=31), (1..=2, 1..=12), (4, 2000..=2099)]
                    | [(1..=2, 1..=12), (1..=2, 1..=31), (4, 2000..=2099)]
                    | [(4, 2000..=2099), (1..=2, 1..=12), (1..=2, 1..=31)]
            )
        )
    });
    let is_version = matches!(
        parts(run, '.').as_deref(),
        Some(
            [(1..=2, _), (1..=2, _), (1..=2, _)]
                | [(_, 0..=255), (_, 0..=255), (_, 0..=255), (_, 0..=255)]
        )
    );
    is_clock || is_date || is_version
}

/// The number at `at`, if one is there.
fn number_at(tokens: &[Token], at: Option<usize>) -> Option<Number> {
    match tokens.get(at?) {
        Some(Token::Number(number)) => Some(*number),
        _ => None,
    }
}

/// Rule 1: an axis and its number, or two directions with theirs.
fn names_axes(tokens: &[Token]) -> bool {
    let is_duration = is_a_duration(tokens);
    let mut named = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let Token::Word(word) = token else { continue };
        let letter = match word.as_str() {
            "x" => Some(Axis::X),
            "y" => Some(Axis::Y),
            "z" => Some(Axis::Z),
            _ => None,
        };
        let direction = DIRECTIONS
            .iter()
            .find_map(|(direction, axis)| (direction == word).then_some(*axis));
        let Some(axis) = letter.or(direction) else {
            continue;
        };
        let before = number_at(tokens, at.checked_sub(1));
        let behind = tokens
            .iter()
            .enumerate()
            .skip(at + 1)
            .find(|(_, token)| !matches!(token, Token::Mark(_)))
            .and_then(|(at, _)| number_at(tokens, Some(at)))
            .filter(|number| number.before != Beside::Unit);
        let is_glued_behind = before.is_some_and(|number| number.behind == Beside::Letter);
        if is_duration && is_glued_behind {
            // A unit of time.
            continue;
        }
        let is_glued_before = behind.is_some_and(|number| number.before == Beside::Letter);
        let is_in_front = behind.is_some() && !is_glued_before && before.is_none();
        let is_glued = is_glued_before || is_glued_behind;
        if letter.is_some() && (is_in_front || (is_glued && axis != Axis::X)) {
            return true;
        }
        if before.is_some() || behind.is_some() {
            named.push(axis);
        }
    }
    named.iter().any(|axis| Some(axis) != named.first())
}

/// Whether the line's numbers have units of time, two or more of them, the
/// longer ones first: `2w 3d 10s`. Weeks and seconds alone are none, since
/// `100w 200s` is west and south. No other units are letters of the compass.
fn is_a_duration(tokens: &[Token]) -> bool {
    let units: Vec<&str> = tokens
        .windows(2)
        .filter_map(|two| match two {
            [Token::Number(number), Token::Word(unit)] if number.behind == Beside::Letter => {
                Some(unit.as_str())
            }
            _ => None,
        })
        .collect();
    // Each one is looked for behind the one before it, so an `m` is a month
    // where that still fits.
    let mut shorter = UNITS.iter();
    units.len() >= 2
        && units != ["w", "s"]
        && (units.iter()).all(|unit| shorter.any(|names| names.contains(unit)))
}

/// Rule 2: a word for coordinates or for a place, and its numbers.
fn names_a_place(tokens: &[Token]) -> bool {
    let has = |words: &[&str]| {
        tokens
            .iter()
            .any(|token| matches!(token, Token::Word(word) if words.contains(&word.as_str())))
    };
    let numbers: usize = tokens
        .iter()
        .map(|token| match token {
            Token::Number(_) => 1,
            // Behind such a word it's no date.
            Token::Dated => 3,
            Token::Word(_) | Token::Mark(_) => 0,
        })
        .sum();
    (numbers >= 1 && has(&COORDINATES)) || (numbers >= 2 && has(&PLACES))
}

/// Rule 3: numbers in a row.
fn has_numbers_in_a_row(tokens: &[Token]) -> bool {
    // An `x` between two numbers is a mark, with or without spaces.
    let is_an_x_between = |at: Option<usize>| {
        at.is_some_and(|at| {
            matches!(tokens.get(at), Some(Token::Word(word)) if word == "x")
                && number_at(tokens, at.checked_sub(1)).is_some()
                && number_at(tokens, at.checked_add(1)).is_some()
        })
    };
    let mut last: Option<Number> = None;
    let mut numbers = 0;
    let mut marks = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        match token {
            Token::Number(number)
                if number.before != Beside::Unit
                    && match number.behind {
                        Beside::Nothing => true,
                        Beside::Letter => is_an_x_between(at.checked_add(1)),
                        Beside::Unit => false,
                    } =>
            {
                // The first number may end a word, and then the label, too:
                // `Lobby5 12` and `Top1: 500`, but not `Base100/64/200`.
                let ended_a_label = numbers == 1
                    && last.is_some_and(|last| last.before == Beside::Letter)
                    && matches!(marks.as_slice(), [] | [':']);
                if ended_a_label {
                    last = None;
                    numbers = 0;
                }
                numbers += 1;
                if numbers >= 3 || last.is_some_and(|last| !is_no_place(last, *number, &marks)) {
                    return true;
                }
                last = Some(*number);
                marks.clear();
            }
            Token::Mark(mark) => marks.push(*mark),
            Token::Word(_) if is_an_x_between(Some(at)) => marks.push('x'),
            Token::Word(_) | Token::Number(_) | Token::Dated => {
                last = None;
                numbers = 0;
                marks.clear();
            }
        }
    }
    false
}

/// Whether two numbers with `marks` between them are something else than a
/// place: a count of a whole, a range or a product.
fn is_no_place(first: Number, second: Number, marks: &[char]) -> bool {
    let is_whole = || {
        let sizes = first.size.zip(second.size);
        sizes.is_some_and(|(part, whole)| part <= whole)
    };
    !first.is_negative
        && !second.is_negative
        && match marks {
            ['/' | '|' | '-'] => is_whole(),
            ['x' | '×' | '*'] => true,
            _ => false,
        }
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
        '\u{0299}' => 'b',
        '\u{0262}' => 'g',
        '\u{029C}' => 'h',
        '\u{1D0A}' => 'j',
        '\u{1D0D}' => 'm',
        '\u{1D1C}' => 'u',
        '\u{1D20}' => 'v',
        '\u{1D21}' => 'w',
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
    #[case::another_mark_behind_an_axis("X \u{BB} 100")]
    #[case::another_mark_behind_a_direction("N> 100 W> 200")]
    // A word for coordinates.
    #[case::a_word_and_two_numbers("Coords 100/200")]
    #[case::a_german_word("Koordinaten: 100")]
    #[case::a_misspelt_word("Cords: 100/200")]
    #[case::a_word_in_small_capitals("\u{1D04}\u{1D0F}\u{1D0F}\u{280}\u{1D05}s 100/200")]
    #[case::the_axes_as_one_word("XYZ: 100 / 64 / 200")]
    #[case::a_place_and_two_numbers("Position 100/200")]
    #[case::a_word_and_a_clocks_form("Coords 10:20:30")]
    #[case::a_place_and_a_versions_form("Position 10.64.20")]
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
    #[case::an_icon_between_two("Base 5678\u{E000}1234")]
    // Whatever stands between them (the review's list, and what's like it).
    #[case::middle_dots("Base 100 \u{B7} 64 \u{B7} -200")]
    #[case::bullets("Base 100 \u{2022} 64 \u{2022} -200")]
    #[case::angle_quotes("Base 100 \u{BB} 64 \u{BB} -200")]
    #[case::underscores("Base 100_64_-200")]
    #[case::two_with_a_middle_dot("Base 1234 \u{B7} 5678")]
    #[case::the_height_in_brackets("Base 100 (64) 200")]
    #[case::two_marks_at_once("Base 100 // 200")]
    #[case::colons("Base 100:64:-200")]
    #[case::colons_above_zero("Base 100:64:200")]
    #[case::two_with_a_colon("Base 1234:5678")]
    #[case::minutes_beyond_an_hour("Base 10:64:20")]
    #[case::hours_beyond_a_clock("Base 100:20:30")]
    #[case::signs_that_only_divide("Base 100#64#200")]
    #[case::two_with_a_sign_that_only_divides("Base 1234$5678")]
    // One mark between two, which no amount has there.
    #[case::two_with_a_comma("Base 1234,5678")]
    #[case::two_with_a_comma_below_zero("Base -1234,5678")]
    #[case::two_farther_out("Base 12345,67890")]
    #[case::two_with_the_first_nearer("Base 100,2000")]
    #[case::two_with_a_dot("Base 1234.5678")]
    #[case::two_of_unequal_lengths("Base 12,34567")]
    #[case::two_with_the_second_nearer("Base 1234,567")]
    #[case::two_with_the_second_nearer_below_zero("Base -1234,567")]
    #[case::two_with_the_second_nearer_and_a_dot("Base 12345.678")]
    // The first at the end of a word.
    #[case::the_first_glued("Base100/64/200")]
    #[case::the_first_glued_to_an_x("x100/64/200")]
    #[case::the_first_glued_with_spaces("Base100 / 64 / 200")]
    #[case::two_glued_with_a_comma("Base1234,5678")]
    #[case::two_glued_with_a_comma_and_a_space("Base1234, 5678")]
    #[case::two_glued_that_fall("Base5678/1234")]
    #[case::the_first_glued_with_colons("Base100:64:200")]
    #[case::an_x_between("Base 100x64x200")]
    #[case::an_x_between_with_spaces("Base 100 x 64 x 200")]
    #[case::an_x_between_the_first_two("Base 100x64 200")]
    #[case::a_times_sign("Base 100\u{D7}64\u{D7}200")]
    #[case::two_with_an_x_below_zero("Base 100x-200")]
    #[case::a_whole_below_its_part("Base 5678/1234")]
    #[case::a_whole_below_its_part_with_decimals("Base 5678.123/1234.567")]
    #[case::too_many_decimals_to_compare("Base 100.12345/200.12345")]
    #[case::a_range_that_falls("Base 5678-1234")]
    #[case::dots("Base 100.64.200")]
    #[case::dots_and_one_below_zero("Base 100.64.-200")]
    #[case::no_version_of_five("Base 1.2.3.4.5")]
    #[case::no_date_of_that_month("Base 29/13/2026")]
    #[case::no_date_of_that_year("Base 29/12/1026")]
    #[case::no_date_with_a_fourth("Base 29/12/2026/5")]
    #[case::the_first_in_a_word("Lobby5 100 200")]
    // An axis glued to its number.
    #[case::a_height_alone("Y64")]
    #[case::a_height_below_zero("y-12")]
    #[case::the_other_axis_below_zero("x-200")]
    #[case::a_depth_alone("Z200")]
    #[case::a_height_behind_its_number("64y")]
    #[case::a_depth_behind_its_number("200z")]
    #[case::an_axis_and_more_in_a_row("Base x100,64,200")]
    // The compass.
    #[case::two_directions("N 100 W 200")]
    #[case::two_directions_glued("S100 E200")]
    #[case::two_directions_behind_their_numbers("100N 200W")]
    #[case::directions_no_duration_has("100s 200w")]
    #[case::directions_a_duration_has("100W 200S")]
    #[case::the_same_in_small_letters("Base 100w 200s")]
    #[case::the_same_with_a_mark("100W, 200S")]
    #[case::directions_as_words("100 North, 200 West")]
    #[case::german_directions("100 Nord 200 Ost")]
    #[case::whole_german_words("Norden 100 Westen 200")]
    #[case::whole_german_words_behind("100 S\u{FC}den, 200 Osten")]
    #[case::a_german_word_without_its_umlaut("Sueden 100 Osten 200")]
    #[case::german_adverbs("100 n\u{F6}rdlich, 200 \u{F6}stlich")]
    #[case::more_german_adverbs("100 s\u{FC}dlich, 200 westlich")]
    #[case::german_adverbs_without_their_umlauts("100 noerdlich, 200 oestlich")]
    #[case::the_last_adverb_without_its_umlaut("100 suedlich, 200 westlich")]
    #[case::a_height_among_them("Y 64 N 100")]
    // Held back by mistake: each is written as a place is, too.
    #[case::an_amount_in_groups_with_spaces("Money 1 234 567")]
    #[case::an_amount_in_two_groups("Money 1 234")]
    #[case::an_amount_and_its_change("Money 5.000 -200")]
    #[case::a_rank_and_a_score("Rank 3 1200")]
    #[case::a_numbered_label("Top 1 500")]
    #[case::a_boost_with_a_space("Booster x 2")]
    #[case::a_number_of_items_with_a_space("Keys x 3")]
    #[case::three_measurements("TPS 20.0, 19.8, 20.0")]
    #[case::three_counts("Online 12 / 40 / 100")]
    #[case::a_place_in_a_queue_of_many("Position 12/40")]
    #[case::a_short_date("29/12/26")]
    #[case::a_day_and_a_month("29/12")]
    #[case::kills_and_deaths("K/D 12/5")]
    #[case::a_result("Score 3:1")]
    #[case::a_value_on_each_side_of_an_icon("Kills 12\u{E000}5")]
    #[case::two_values_with_a_bar("Kills 12 | 5")]
    #[case::a_value_in_brackets("Level 12 (45)")]
    #[case::a_season_and_an_episode("S 12 E 4")]
    #[case::three_dimensions("Arena 16x16x16")]
    #[case::years_alone("Play time 2y")]
    #[case::weeks_and_seconds("Play time 2w 10s")]
    #[case::a_long_version("Bedrock 1.21.124")]
    #[case::hours_above_99("Play time 123:45:10")]
    #[case::an_amount_with_four_decimals("Money 1234.5678")]
    #[case::an_amount_with_three_decimals("Money 1234.567")]
    #[case::a_rate_with_five_decimals("Rate 0.00012")]
    #[case::an_amount_of_sixteen_digits_in_groups("Money 1.234.567.890.123.456")]
    #[case::an_amount_in_groups_of_two("Money 12,34,567")]
    #[case::a_rank_named_as_an_axis("Rank X 500")]
    #[case::opening_hours("Open 18:00-20:00")]
    #[case::an_address_with_its_port("192.0.2.10:25565")]
    #[case::a_numbered_label_and_a_value_in_brackets("Level5 (45)")]
    fn coordinates_are_recognized(#[case] line: &str) {
        assert!(reads_as_coordinates(line));
    }

    #[rstest]
    #[case::nothing("")]
    #[case::a_word("Money")]
    #[case::an_amount("Money 270,30M")]
    #[case::a_grouped_amount("Money 1.234.567,89")]
    #[case::a_grouped_amount_with_commas("Money 1,234,567")]
    #[case::an_amount_with_a_comma("Money 270,30")]
    #[case::four_decimals_behind_two_digits("Rate 12,3456")]
    #[case::four_decimals_and_a_suffix("Money 123.4567M")]
    #[case::two_decimals_from_a_thousand_up("Money 1234,56")]
    #[case::three_decimals_and_a_suffix("Money 1234.567M")]
    #[case::a_price_with_three_decimals("Shop $1234.567")]
    #[case::three_decimals_behind_three_digits("Money 123.456")]
    #[case::a_price_with_four_decimals("Shop $123.4567")]
    #[case::a_count("Stars 12")]
    #[case::a_count_below_zero("Karma -5")]
    #[case::a_count_of_a_whole("Online 12/40")]
    #[case::a_count_of_a_whole_apart("Online 12 / 40")]
    #[case::a_count_of_as_many("Online 40/40")]
    #[case::a_count_of_a_grouped_whole("Online 900/1.000")]
    #[case::a_play_time("Play time 12d 4h")]
    #[case::a_play_time_of_years("Play time 1y 20d 3h")]
    #[case::a_play_time_of_weeks("Play time 2w 3d 10s")]
    #[case::a_play_time_of_weeks_and_days("Play time 2w 3d")]
    #[case::a_play_time_of_minutes("Event 4m 30s")]
    #[case::a_play_time_with_months("Play time 1y 2m 3d")]
    #[case::a_play_time_with_months_and_minutes("Play time 1y 2m 3d 4h 5m")]
    #[case::a_countdown("Event 04m 30s")]
    #[case::a_ping("Ping 45ms")]
    #[case::a_clock("Time 12:30")]
    #[case::a_clock_with_seconds("Time 12:30:45")]
    #[case::a_clock_behind_a_colon("Time:12:30")]
    #[case::a_countdown_in_minutes("Round 1:05")]
    #[case::a_date("29.12.2026")]
    #[case::a_short_date_with_dots("29.12.26")]
    #[case::a_date_with_slashes("29/12/2026")]
    #[case::a_date_with_the_month_first("12/29/2026")]
    #[case::a_date_with_dashes("2026-12-29")]
    #[case::a_date_and_a_clock("29/12/2026 12:30")]
    #[case::a_version("Paper 26.4.1")]
    #[case::an_address("192.0.2.10")]
    #[case::a_boost("Booster x2")]
    #[case::a_boost_and_a_number("Booster x2 500")]
    #[case::a_boost_behind_its_number("Booster 2x")]
    #[case::a_product("Keys 3 x 5")]
    #[case::a_glued_product("Keys 3x5")]
    #[case::a_product_with_a_times_sign("Keys 3 \u{D7} 5")]
    #[case::a_range("Lobby 1-5")]
    #[case::a_count_of_a_whole_with_a_bar("Online 12 | 40")]
    #[case::a_count_of_a_whole_with_an_icon("Online 12\u{E000}40")]
    #[case::a_share_behind_a_number("Level 12 45%")]
    #[case::a_price_behind_a_number("Shop 3 $500")]
    #[case::a_price_before_a_number("Shop 500\u{20AC} 3")]
    #[case::two_prices_below_zero("Shop $-5 $-7")]
    #[case::a_place_in_an_order_behind_an_axis("Team X #3")]
    #[case::a_place_in_an_order("Rank #3 1200")]
    #[case::a_number_in_a_word("Tier-2 Miner")]
    #[case::a_number_behind_one_in_a_word("Lobby5 12")]
    #[case::a_value_behind_a_numbered_label("Top1: 500")]
    #[case::a_glued_count_of_a_whole("Lobby5/12")]
    #[case::a_count_of_a_whole_behind_a_numbered_label("Lobby5 12/40")]
    #[case::a_place_in_a_queue("Position 12")]
    #[case::an_axis_without_a_number("Generation X")]
    #[case::one_direction("Floor 5 E 3")]
    #[case::one_direction_glued("N100")]
    #[case::two_directions_along_one_axis("S 5 N 3")]
    #[case::two_boosts("Boosters x2 x3")]
    #[case::values_with_words_between("Kills 12 Deaths 5")]
    fn other_lines_are_not(#[case] line: &str) {
        assert!(!reads_as_coordinates(line));
    }

    /// Two or three numbers can be a place and read as something else that
    /// servers show far more often.
    #[rstest]
    #[case::a_count_of_a_whole("Base 1234/5678")]
    #[case::a_range("Base 1234-5678")]
    #[case::an_icon_for_the_slash("Base 1234\u{E000}5678")]
    #[case::a_product("Base 100x200")]
    #[case::a_clock("Base 10:20:30")]
    #[case::a_version("Base 10.64.20")]
    #[case::one_number_in_groups("Base 100,120,200")]
    #[case::one_axis_that_may_be_a_boost("X100")]
    #[case::a_decimal_comma("Base 100,200")]
    #[case::a_nearer_one_with_a_decimal_comma("Chunk 12,34")]
    #[case::a_numbered_label("Base1234:5678")]
    #[case::axes_in_letters_that_arent_folded("\u{1D417}: 100 \u{1D419}: 200")]
    #[case::numbers_with_units("Base 100m 64m 200m")]
    #[case::a_height_and_directions_a_duration_has("64Y 100W 200S")]
    fn a_place_written_as_something_else_is_let_through(#[case] line: &str) {
        assert!(!reads_as_coordinates(line));
    }

    proptest! {
        /// However a server words it: three whole numbers with one of these
        /// between them, with anything in front. The class leaves out the
        /// signs that say what a number counts (`$`, `#`, `%`), and the comma
        /// and the dot, which the list has: out here the three are never one
        /// number in groups. Of two numbers with either between them that
        /// can't be said, and the tables above hold what's told apart.
        #[test]
        fn three_numbers_in_a_row_are_coordinates(
            label in "[A-Za-z:]{0,12}",
            // Farther out than a clock, a date or a version goes.
            x in prop_oneof![-30_000_000..-10_000_i32, 10_000..30_000_000_i32],
            (y, z) in (-64..320_i32, -30_000_000..30_000_000_i32),
            between in prop_oneof![
                prop::sample::select(vec![
                    " ", ", ", " / ", "/", "; ", " | ", ":", "x", " x ", ".", ",",
                ])
                    .prop_map(str::to_owned),
                "[ -~&&[^0-9a-zA-Z$#%.,]]",
            ],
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
