//! [`Sidebar`]: the lines a player sees at one moment, and reading a value
//! from them by its label.

use core::fmt;

use super::coordinates::reads_as_coordinates;
use super::reader::{Begins, from_a_labels_start, value_of};
use super::text::{HudText, shown};
use super::{Label, ValueKind, ValueRead};
use crate::script::menu::ServerText;

/// A server's sidebar at one moment, as the bot's player would see it.
///
/// It's a copy: nothing here changes with the game.
/// [`Board::sidebar`](super::Board::sidebar) makes one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sidebar(Seen);

/// What of a sidebar is known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Seen {
    /// Nobody can say which sidebar is shown, if any.
    #[default]
    NotKnown,
    /// The server shows none.
    Nothing,
    /// These lines, top first.
    Lines {
        lines: Vec<Line>,
        /// Whether these are all its lines.
        complete: bool,
    },
}

/// One line as it's drawn. Its [`Debug`](fmt::Debug) shows no line that
/// reads as coordinates.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Line {
    /// The team's prefix, the entry's name and the team's suffix, joined.
    pub(super) text: String,
    /// Whether the text goes on where it ends here.
    pub(super) goes_on: bool,
    /// What stands at the line's other end.
    pub(super) number: Number,
    /// Whether every part of it is as the server has it now.
    pub(super) current: bool,
}

impl fmt::Debug for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut line = f.debug_struct("Line");
        if self.reads_as_coordinates() {
            line.field("text", &format_args!("(coordinates)"));
        } else {
            line.field("text", &self.text).field("number", &self.number);
        }
        line.field("goes_on", &self.goes_on)
            .field("current", &self.current)
            .finish()
    }
}

impl Line {
    fn given_out(&self) -> SidebarLine {
        if !self.current {
            return SidebarLine::NotKnown;
        }
        if self.reads_as_coordinates() {
            return SidebarLine::Coordinates;
        }
        let (text, _) = shown(from_a_labels_start(&self.text), SidebarLine::MAX_CHARS);
        let (number, _) = shown(self.number.as_str(), SidebarLine::MAX_CHARS);
        SidebarLine::Shown { text, number }
    }

    /// Reads `rest`, this line's text behind `label`, as `kind` says.
    fn read(&self, label: &Label, rest: &str, kind: ValueKind) -> ValueRead {
        if self.reads_as_coordinates() {
            return ValueRead::NotKnown;
        }
        let is_parted = label.is_parted_by_a_dash(rest);
        let rest = rest.trim();
        let (value, is_whole) = match (&self.number, rest.is_empty()) {
            (Number::Fixed(number), _) => {
                let number_whole = !number.is_cut();
                let both = format!("{rest} {}", number.as_str().trim());
                (both.trim().to_owned(), number_whole)
            }
            (Number::Score(score), true) => (score.as_str().to_owned(), false),
            (Number::Score(_) | Number::Blank, _) => (rest.to_owned(), true),
        };
        let (text, all) = shown(&value, ValueRead::MAX_CHARS);
        let is_certain =
            is_whole && all && !self.goes_on && !is_parted && !value.contains(HudText::ICON);
        match value_of(&value, kind) {
            Some(value) if is_certain => ValueRead::Read { value, text },
            _ => ValueRead::OwnText(text),
        }
    }

    /// Whether the line reads as coordinates, with what stands in its
    /// number's place. A score is left out beside another number: there it
    /// sorts the lines, and `Money 5` at the score 12 is no pair of numbers.
    fn reads_as_coordinates(&self) -> bool {
        let is_joined = match &self.number {
            Number::Blank => false,
            Number::Fixed(_) => true,
            Number::Score(_) => !self.text.contains(char::is_numeric),
        };
        if is_joined {
            reads_as_coordinates(&format!("{} {}", self.text, self.number.as_str()))
        } else {
            reads_as_coordinates(&self.text)
        }
    }
}

/// What stands in the place of a line's number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Number {
    /// Nothing.
    Blank,
    /// The score, which most servers only sort their lines by.
    Score(HudText),
    /// A text the server put there.
    Fixed(HudText),
}

impl Number {
    /// Its text, icons marked.
    fn as_str(&self) -> &str {
        match self {
            Self::Blank => "",
            Self::Score(text) | Self::Fixed(text) => text.as_str(),
        }
    }
}

/// One line of a sidebar, as [`Sidebar::lines`] gives it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarLine {
    /// A line a player reads.
    Shown {
        /// Its text from where a label would begin: without the spaces and
        /// icons in front of it, an icon behind that as a box (`□`), and at
        /// most [`SidebarLine::MAX_CHARS`] characters.
        text: ServerText,
        /// What stands at its other end in the number's place, if anything.
        number: ServerText,
    },
    /// A line that reads as coordinates. Its text is never given out.
    Coordinates,
    /// A line of which the server sent something that the bot couldn't read
    /// or keep.
    NotKnown,
}

impl SidebarLine {
    /// The most characters of a line's text, and of its number's.
    pub const MAX_CHARS: usize = 128;
}

impl Sidebar {
    /// The most lines a game draws.
    pub const MAX_LINES: usize = 15;

    /// A sidebar nobody can say anything of.
    #[must_use]
    pub const fn not_known() -> Self {
        Self(Seen::NotKnown)
    }

    /// No sidebar: the server shows none.
    pub(super) const fn nothing() -> Self {
        Self(Seen::Nothing)
    }

    /// The sidebar with `lines`, top first; `complete` if they're all of it.
    pub(super) const fn of(lines: Vec<Line>, complete: bool) -> Self {
        Self(Seen::Lines { lines, complete })
    }

    /// The lines a player sees, top first: at most [`Sidebar::MAX_LINES`].
    /// `None` where nobody can say which sidebar is shown.
    #[must_use]
    pub fn lines(&self) -> Option<Vec<SidebarLine>> {
        match &self.0 {
            Seen::NotKnown => None,
            Seen::Nothing => Some(Vec::new()),
            Seen::Lines { lines, .. } => Some(lines.iter().map(Line::given_out).collect()),
        }
    }

    /// Reads the value behind `label` as `kind` says: what follows it in
    /// the one line that begins with it, or, where nothing does, the text the
    /// server put in the place of that line's number.
    ///
    /// - **Read** is only what a player can't read otherwise: the line is
    ///   there once, whole and as the server has it now, no icon stands
    ///   behind the label, and the value has one reading. A `-` right behind
    ///   the label's last letter or digit divides the two and is no sign:
    ///   `Money-5` isn't read, `Money -5` is.
    /// - A line that isn't current counts by the words it had last: with the
    ///   label, it's not known whether it's still that line.
    /// - A line nobody could read has no words, so it's never a second line
    ///   with the label. It only keeps a label from being missing.
    /// - **A score alone is never read as the value,** only shown: many
    ///   servers number their lines with it to sort them.
    #[must_use]
    pub fn read(&self, label: &Label, kind: ValueKind) -> ValueRead {
        let (lines, complete) = match &self.0 {
            Seen::NotKnown => return ValueRead::NotKnown,
            Seen::Nothing => return ValueRead::Missing,
            Seen::Lines { lines, complete } => (lines, *complete),
        };
        let mut found = lines
            .iter()
            .map(|line| (line, label.begins(&line.text, line.goes_on)))
            .filter(|(_, begins)| *begins != Begins::No);
        match (found.next(), found.next()) {
            (Some((line, Begins::With(rest))), None) if line.current => {
                line.read(label, rest, kind)
            }
            (None, _) if complete && lines.iter().all(|line| line.current) => ValueRead::Missing,
            _ => ValueRead::NotKnown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Value;
    use super::super::text::Piece;
    use super::*;
    use rstest::rstest;

    const AMOUNT: ValueKind = ValueKind::Amount { mark: None };

    fn text(text: &str) -> HudText {
        [Piece::Text(text)].into_iter().collect()
    }

    /// A line as the user's server draws it: all of it in the text.
    fn line(drawn: &str) -> Line {
        Line {
            text: text(drawn).as_str().to_owned(),
            goes_on: false,
            number: Number::Blank,
            current: true,
        }
    }

    fn sidebar(lines: &[&str]) -> Sidebar {
        Sidebar::of(lines.iter().map(|drawn| line(drawn)).collect(), true)
    }

    fn label(text: &str) -> Label {
        Label::try_new(text).unwrap()
    }

    fn own(text: &str) -> ValueRead {
        ValueRead::OwnText(ServerText::clean(text, 64))
    }

    fn amount(value: f64, text: &str) -> ValueRead {
        ValueRead::Read {
            value: Value::Amount(value),
            text: ServerText::clean(text, 64),
        }
    }

    #[test]
    fn a_value_is_read_by_its_lines_label_with_the_servers_own_text() {
        let sidebar = sidebar(&[
            "",
            "  \u{E101} Money 270,30M  ",
            "  \u{E102} Stars 12  ",
            "  \u{E103} Clan Miners  ",
            " ",
        ]);

        assert_eq!(
            sidebar.read(&label("Money"), AMOUNT),
            amount(270_300_000.0, "270,30M")
        );
        assert_eq!(
            sidebar.read(&label("Stars"), ValueKind::Count),
            ValueRead::Read {
                value: Value::Count(12),
                text: ServerText::clean("12", 64)
            }
        );
        assert_eq!(
            sidebar.read(&label("Clan"), ValueKind::Text),
            ValueRead::Read {
                value: Value::Words,
                text: ServerText::clean("Miners", 64)
            }
        );
        assert_eq!(
            sidebar.read(&label("Gems"), ValueKind::Count),
            ValueRead::Missing
        );
    }

    #[rstest]
    #[case::nobody_knows_the_decimal_mark("Money 1.234", "1.234")]
    #[case::another_word("Money loading", "loading")]
    #[case::nothing_there("Money  ", "")]
    #[case::an_icon_behind_the_number("Money 1 \u{E101}", "1 \u{25A1}")]
    #[case::an_icon_in_the_number("Money 1\u{E101}5", "1\u{25A1}5")]
    #[case::an_icon_before_the_number("Money \u{E101} 15", "\u{25A1} 15")]
    // What a player can't read, or reads as an old price.
    #[case::an_obfuscated_number("Money §k12345", "\u{25A1}")]
    #[case::an_obfuscated_end("Money 1§k2", "1\u{25A1}")]
    #[case::a_number_struck_through("Money §m500", "\u{25A1}")]
    #[case::a_number_behind_an_old_one("Money §m500§r 400", "\u{25A1} 400")]
    #[case::a_gap_in_the_number("Money 5\u{3164}7", "5\u{25A1}7")]
    #[case::a_tab_in_the_number("Money 5\t7", "5\u{25A1}7")]
    // The dash divides the label from its value, or it's a sign.
    #[case::a_dash_right_behind_the_label("Money-270,30M", "-270,30M")]
    // A player may read its digits in another order.
    #[case::a_number_turned_round("Money \u{202E}12345", "\u{25A1}12345")]
    #[case::a_mark_of_direction_in_the_number("Money 1\u{200E}5", "1\u{25A1}5")]
    fn what_isnt_certain_is_the_servers_own_text(#[case] drawn: &str, #[case] shown: &str) {
        assert_eq!(sidebar(&[drawn]).read(&label("Money"), AMOUNT), own(shown));
    }

    #[rstest]
    #[case::a_range("Lobby 1", "Lobby 1-5", AMOUNT, own("-5"))]
    #[case::behind_a_letter_outside_ascii("Men\u{FC}", "Men\u{FC}-5", AMOUNT, own("-5"))]
    #[case::words("Clan", "Clan-Miners", ValueKind::Text, own("-Miners"))]
    #[case::behind_a_currency(
        "Guthaben \u{20AC}",
        "Guthaben \u{20AC}-270,30M",
        AMOUNT,
        own("-270,30M")
    )]
    #[case::behind_a_bracket("Money (all)", "Money (all)-5", AMOUNT, own("-5"))]
    #[case::behind_a_star("Stars \u{2605}", "Stars \u{2605}-12", AMOUNT, own("-12"))]
    #[case::behind_a_space("Money", "Money -5", AMOUNT, amount(-5.0, "-5"))]
    #[case::behind_a_sign_and_a_space(
        "Guthaben \u{20AC}", "Guthaben \u{20AC} -5", AMOUNT, amount(-5.0, "-5")
    )]
    #[case::behind_a_colon("Money:", "Money:-5", AMOUNT, amount(-5.0, "-5"))]
    #[case::behind_an_equals_sign("Money =", "Money =-5", AMOUNT, amount(-5.0, "-5"))]
    #[case::between_words("Clan", "Clan Mini-Miners", ValueKind::Text, ValueRead::Read {
        value: Value::Words,
        text: ServerText::clean("Mini-Miners", 64),
    })]
    fn a_dash_right_behind_a_word_is_no_sign(
        #[case] named: &str,
        #[case] drawn: &str,
        #[case] kind: ValueKind,
        #[case] read: ValueRead,
    ) {
        assert_eq!(sidebar(&[drawn]).read(&label(named), kind), read);
    }

    /// The server put it at the line's other end: nothing joins the two.
    #[test]
    fn a_sign_in_the_numbers_place_is_one() {
        let line = Line {
            number: Number::Fixed(text("-5")),
            ..line("Money")
        };

        let read = Sidebar::of(vec![line], true).read(&label("Money"), AMOUNT);

        assert_eq!(read, amount(-5.0, "-5"));
    }

    #[test]
    fn a_reset_gives_the_letters_back() {
        let sidebar = sidebar(&["§kxx§r Money 5M", "§m---§r Stars 12"]);

        assert_eq!(sidebar.read(&label("Money"), AMOUNT), amount(5e6, "5M"));
        assert_eq!(sidebar.read(&label("Stars"), AMOUNT), amount(12.0, "12"));
    }

    /// Whoever prints a sidebar never prints a place, wherever on the line
    /// it stands and however old the line is.
    #[test]
    fn debugging_shows_no_line_that_reads_as_coordinates() {
        let sidebar = Sidebar::of(
            vec![
                line("Money 5M"),
                line("Base 7531 64 -2468"),
                Line {
                    number: Number::Fixed(text("7531 64 -2468")),
                    ..line("Base")
                },
                Line {
                    current: false,
                    ..line("Base 7531 64 -2468")
                },
            ],
            true,
        );

        for printed in [format!("{sidebar:?}"), format!("{sidebar:#?}")] {
            assert!(printed.contains("Money 5M"), "{printed}");
            for part in ["7531", "2468", "Base"] {
                assert!(!printed.contains(part), "{printed}");
            }
            assert_eq!(printed.matches("coordinates").count(), 3, "{printed}");
        }
    }

    /// Only the server's resource pack says what the icon says.
    #[test]
    fn words_with_an_icon_among_them_are_never_certain() {
        let sidebar = sidebar(&["Rank \u{E101} Knight"]);

        assert_eq!(
            sidebar.read(&label("Rank"), ValueKind::Text),
            own("\u{25A1} Knight")
        );
    }

    #[test]
    fn a_long_value_is_cut_and_never_certain() {
        let drawn = format!("Clan {}", "a".repeat(100));

        let read = sidebar(&[&drawn]).read(&label("Clan"), ValueKind::Text);

        assert_eq!(read, own(&"a".repeat(ValueRead::MAX_CHARS)));
    }

    /// `Money 1` cut behind the 1 may have been `Money 150M`.
    #[test]
    fn a_line_thats_cut_is_never_read_for_certain() {
        let cut = Line {
            goes_on: true,
            ..line("Money 1")
        };

        let read = Sidebar::of(vec![cut], true).read(&label("Money"), AMOUNT);

        assert_eq!(read, own("1"));
    }

    #[test]
    fn a_line_cut_before_the_labels_end_may_be_its_line() {
        let cut = Line {
            goes_on: true,
            ..line("   ")
        };

        let alone = Sidebar::of(vec![cut.clone()], true);
        let beside = Sidebar::of(vec![line("Money 5"), cut], true);

        assert_eq!(alone.read(&label("Money"), AMOUNT), ValueRead::NotKnown);
        assert_eq!(beside.read(&label("Money"), AMOUNT), ValueRead::NotKnown);
    }

    #[test]
    fn two_lines_with_the_label_are_never_chosen_between() {
        let sidebar = sidebar(&["Money 5M", "Money 5M"]);

        assert_eq!(sidebar.read(&label("Money"), AMOUNT), ValueRead::NotKnown);
    }

    #[test]
    fn a_longer_words_line_isnt_the_labels() {
        let sidebar = sidebar(&["Moneybags 7", "Money 5"]);

        assert_eq!(sidebar.read(&label("Money"), AMOUNT), amount(5.0, "5"));
    }

    #[rstest]
    #[case::in_the_text("Base 100 64 -200", Number::Blank)]
    #[case::as_an_amount_would_be("Base 1234,5678", Number::Blank)]
    #[case::as_one_below_zero_would_be("Base -1234,5678", Number::Blank)]
    #[case::an_axis_as_the_label("Base X: 100", Number::Blank)]
    #[case::in_the_numbers_place("Base Y", Number::Fixed(text("64")))]
    #[case::half_in_the_numbers_place("Base 100", Number::Fixed(text("-200")))]
    #[case::a_score_beside_an_axis("Base Z", Number::Score(text("200")))]
    fn a_line_that_reads_as_coordinates_is_never_given_out(
        #[case] drawn: &str,
        #[case] number: Number,
    ) {
        let sidebar = Sidebar::of(
            vec![Line {
                number,
                ..line(drawn)
            }],
            true,
        );

        for kind in [AMOUNT, ValueKind::Count, ValueKind::Text] {
            assert_eq!(sidebar.read(&label("Base"), kind), ValueRead::NotKnown);
        }
        assert_eq!(sidebar.lines(), Some(vec![SidebarLine::Coordinates]));
    }

    /// A score sorts the lines of many servers, so `Money 5` at the score 12
    /// is a line about money.
    #[test]
    fn a_score_beside_a_value_is_no_part_of_it() {
        let scored = Line {
            number: Number::Score(text("12")),
            ..line("Money 5")
        };

        let read = Sidebar::of(vec![scored], true).read(&label("Money"), AMOUNT);

        assert_eq!(read, amount(5.0, "5"));
    }

    #[rstest]
    #[case::a_text_in_the_numbers_place(
        "Money",
        Number::Fixed(text(" 270,30M ")),
        amount(270_300_000.0, "270,30M")
    )]
    // The score may be the value, or may only sort the lines.
    #[case::a_score("Money", Number::Score(text("12")), own("12"))]
    // Two texts behind the label, one at each end: 1,5 alone would be wrong.
    #[case::a_suffix_in_the_numbers_place("Money 1,5", Number::Fixed(text("M")), own("1,5 M"))]
    #[case::an_empty_text_in_the_numbers_place(
        "Money 1,5",
        Number::Fixed(text(" ")),
        amount(1.5, "1,5")
    )]
    fn what_stands_in_the_numbers_place_follows_the_label(
        #[case] drawn: &str,
        #[case] number: Number,
        #[case] read: ValueRead,
    ) {
        let sidebar = Sidebar::of(
            vec![Line {
                number,
                ..line(drawn)
            }],
            true,
        );

        assert_eq!(sidebar.read(&label("Money"), AMOUNT), read);
    }

    #[test]
    fn a_line_that_may_have_changed_is_not_known() {
        let old = |drawn| Line {
            current: false,
            ..line(drawn)
        };
        let sidebar = Sidebar::of(vec![old("Money 5M"), line("Stars 12")], true);

        assert_eq!(sidebar.read(&label("Money"), AMOUNT), ValueRead::NotKnown);
        assert_eq!(
            sidebar.read(&label("Stars"), ValueKind::Count),
            ValueRead::Read {
                value: Value::Count(12),
                text: ServerText::clean("12", 64)
            }
        );
        // The first line may be about gems by now.
        assert_eq!(sidebar.read(&label("Gems"), AMOUNT), ValueRead::NotKnown);
        // Its old words are one more line with the label, for all anyone knows.
        let twice = Sidebar::of(vec![old("Money 5M"), line("Money 7M")], true);
        assert_eq!(twice.read(&label("Money"), AMOUNT), ValueRead::NotKnown);
    }

    #[test]
    fn a_label_isnt_missing_while_lines_may_be() {
        let sidebar = Sidebar::of(vec![line("Stars 12")], false);

        assert_eq!(sidebar.read(&label("Money"), AMOUNT), ValueRead::NotKnown);
        assert!(matches!(
            sidebar.read(&label("Stars"), AMOUNT),
            ValueRead::Read { .. }
        ));
    }

    #[test]
    fn no_sidebar_has_no_line_and_an_unknown_one_says_so() {
        assert_eq!(
            Sidebar::nothing().read(&label("Money"), AMOUNT),
            ValueRead::Missing
        );
        assert_eq!(Sidebar::nothing().lines(), Some(Vec::new()));

        assert_eq!(
            Sidebar::not_known().read(&label("Money"), AMOUNT),
            ValueRead::NotKnown
        );
        assert_eq!(Sidebar::not_known().lines(), None);
        assert_eq!(Sidebar::default(), Sidebar::not_known());
    }

    #[test]
    fn the_lines_are_given_out_from_where_a_label_begins() {
        let long = "a".repeat(200);
        let sidebar = Sidebar::of(
            vec![
                line("  \u{E101}  Money 5\u{E102}  "),
                Line {
                    number: Number::Fixed(text("12")),
                    ..line("Stars")
                },
                Line {
                    number: Number::Score(text("3")),
                    ..line("Kills")
                },
                line(" "),
                Line {
                    current: false,
                    ..line("Gems 5")
                },
                line(&long),
            ],
            true,
        );

        let shown = |text: &str, number: &str| SidebarLine::Shown {
            text: ServerText::clean(text, 200),
            number: ServerText::clean(number, 200),
        };
        assert_eq!(
            sidebar.lines(),
            Some(vec![
                shown("Money 5\u{25A1}", ""),
                shown("Stars", "12"),
                shown("Kills", "3"),
                shown("", ""),
                SidebarLine::NotKnown,
                shown(&"a".repeat(SidebarLine::MAX_CHARS), ""),
            ])
        );
    }
}
