//! [`HudText`]: one text a server draws over the game, joined from its pieces
//! as a player sees it, cleaned, and with every icon marked.

use crate::script::menu::ServerText;
use crate::text::{SECTION_SIGN, is_bidi_control, is_invisible};

/// A piece of a text a server draws, as it's handed to [`HudText`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece<'a> {
    /// Text a player reads as it's written.
    Text(&'a str),
    /// Text that isn't what a player reads, so each character is an icon, one
    /// without a width too:
    /// - in a font of the server's own, whose resource pack alone says what a
    ///   `1` looks like;
    /// - obfuscated: a client draws other characters all the time;
    /// - struck through: it's crossed out, as an old price is.
    Masked(&'a str),
    /// Something drawn that has no text here: a sprite, a player's head, the
    /// name of a key.
    Drawn,
}

/// A text a server draws over the game: an entry's name, a team's prefix, a
/// number's format.
///
/// - **Cleaned as every text of a server's** ([`ServerText`]): no formatting
///   code, no control character, no line break, no bidirectional control and
///   no invisible character. What of these a player may see something of is an
///   icon, as below. A formatting code (`§` and the character behind
///   it) is one inside a piece alone, as a client reads it: a `§` at a
///   piece's end is dropped and never eats the next piece's first character.
///   Otherwise `1§` and `50M` would read as 10 million.
/// - **Every icon is [`HudText::ICON`]:** a private-use character, a
///   character of a text that's [masked](Piece::Masked), and what has no text
///   at all. What an icon looks like is in the server's resource pack, which a
///   bot never loads; a reader only needs to know that something is drawn
///   there.
/// - **A code can mask too:** what follows `§k` (obfuscated) or `§m` (struck
///   through) is icons until a reset or a colour, which ends both as in the
///   game.
/// - **What may be drawn as a gap is an icon:** a line break, a tab and any
///   other control character, a Hangul filler, a line's separator. Otherwise
///   `5` and `7` with a gap between them would read as 57.
/// - **What turns the text round is an icon:** a bidirectional control. Behind
///   one a player may read `12345` as 54321.
/// - **Only what has no width of its own goes without a trace,** and not in a
///   masked text: what's drawn for it there, a resource pack says.
/// - **At most [`HudText::MAX_CHARS`] characters.** One that's longer is
///   [cut](HudText::is_cut), and nothing is read from it for certain: the
///   rest of a number may be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HudText {
    text: String,
    /// How many characters `text` has.
    chars: usize,
    cut: bool,
}

impl HudText {
    /// The most characters kept of one text.
    pub const MAX_CHARS: usize = 256;

    /// What stands for an icon: a private-use character, which no cleaned
    /// text holds for any other reason.
    pub const ICON: char = '\u{E000}';

    /// Any one character, for what is drawn without a text.
    const DRAWN: &str = "?";

    /// Puts `piece` behind the text. Nothing goes behind a text that's cut.
    pub fn push(&mut self, piece: Piece<'_>) {
        if self.cut {
            return;
        }
        let (raw, all_masked) = match piece {
            Piece::Text(text) => (text, false),
            Piece::Masked(text) => (text, true),
            Piece::Drawn => (Self::DRAWN, true),
        };
        let mut is_masked = all_masked;
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            if c == SECTION_SIGN {
                is_masked = match chars.next().map(|code| code.to_ascii_lowercase()) {
                    Some('k' | 'm') => true,
                    Some('r' | '0'..='9' | 'a'..='f') => all_masked,
                    _ => is_masked,
                };
                continue;
            }
            let is_icon = is_masked || is_a_gap(c) || is_bidi_control(c) || is_private_use(c);
            if !is_icon && is_invisible(c) {
                continue;
            }
            if self.chars == Self::MAX_CHARS {
                self.cut = true;
                return;
            }
            self.text.push(if is_icon { Self::ICON } else { c });
            self.chars += 1;
        }
    }

    /// Notes that more is drawn behind this text than is known.
    pub fn cut(&mut self) {
        self.cut = true;
    }

    /// Whether the text goes on where it ends here.
    #[must_use]
    pub const fn is_cut(&self) -> bool {
        self.cut
    }

    /// The text, each icon as [`HudText::ICON`].
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl<'a> FromIterator<Piece<'a>> for HudText {
    fn from_iter<I: IntoIterator<Item = Piece<'a>>>(pieces: I) -> Self {
        let mut text = Self::default();
        for piece in pieces {
            text.push(piece);
        }
        text
    }
}

/// Whether `c` belongs to one of Unicode's private-use areas, whose
/// characters mean what a server's resource pack draws for them.
const fn is_private_use(c: char) -> bool {
    matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}')
}

/// Whether `c` has no letter and may be drawn as a gap all the same, or as a
/// box: a control character, or one of those a cleaned text leaves out for
/// being blank and not for having no width. The soft hyphen is one: it may be
/// drawn as a hyphen.
const fn is_a_gap(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{AD}'
                | '\u{115F}'
                | '\u{1160}'
                | '\u{180E}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{3164}'
                | '\u{FFA0}'
        )
}

/// What stands for the icons at one place in a text that's shown: the box a
/// client without the server's resource pack draws.
const ICON_SHOWN: char = '\u{25A1}';

/// `text` as it's given out: trimmed, icons that stand together as one
/// [`ICON_SHOWN`], and at most `max_chars` characters of it. Also whether
/// all of it is there.
pub(super) fn shown(text: &str, max_chars: usize) -> (ServerText, bool) {
    let mut boxed = String::new();
    let mut behind_icon = false;
    for c in text.trim().chars() {
        let is_icon = c == HudText::ICON;
        if !is_icon {
            boxed.push(c);
        } else if !behind_icon {
            boxed.push(ICON_SHOWN);
        }
        behind_icon = is_icon;
    }
    let given = ServerText::clean(&boxed, max_chars);
    let whole = given.as_str() == boxed;
    (given, whole)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    /// An icon, as it's marked.
    const I: char = HudText::ICON;

    #[rstest]
    #[case::one_piece(&[Piece::Text("Money 5M")], "Money 5M")]
    #[case::a_word_split_in_two(&[Piece::Text("Mon"), Piece::Text("ey 5M")], "Money 5M")]
    #[case::formatting_codes(&[Piece::Text("§6§lMoney §r5M")], "Money 5M")]
    #[case::a_code_split_in_two(&[Piece::Text("Money 1§"), Piece::Text("50M")], "Money 150M")]
    #[case::a_private_use_character(&[Piece::Text("\u{E123} Money")], "\u{E000} Money")]
    #[case::one_of_the_last_plane(&[Piece::Text("\u{10FFFD}5")], "\u{E000}5")]
    #[case::an_own_font(&[Piece::Masked("a1"), Piece::Text("5")], "\u{E000}\u{E000}5")]
    #[case::a_code_in_an_own_font(&[Piece::Masked("§61")], "\u{E000}")]
    #[case::a_sprite(&[Piece::Drawn, Piece::Text(" 5")], "\u{E000} 5")]
    #[case::obfuscated(&[Piece::Text("Money §k12")], "Money \u{E000}\u{E000}")]
    #[case::struck_through(&[Piece::Text("§m12")], "\u{E000}\u{E000}")]
    #[case::a_capital_code(&[Piece::Text("§K1§M2")], "\u{E000}\u{E000}")]
    #[case::a_reset(&[Piece::Text("§k1§r2")], "\u{E000}2")]
    #[case::a_capital_reset(&[Piece::Text("§k1§R2")], "\u{E000}2")]
    #[case::a_color_ends_it(&[Piece::Text("§k1§a2§m3§F4")], "\u{E000}2\u{E000}4")]
    #[case::another_style_doesnt(&[Piece::Text("§k1§l2§z3")], "\u{E000}\u{E000}\u{E000}")]
    #[case::the_next_piece_has_its_own(&[Piece::Text("§k1"), Piece::Text("2")], "\u{E000}2")]
    #[case::a_reset_in_an_own_font(&[Piece::Masked("1§r2§a3")], "\u{E000}\u{E000}\u{E000}")]
    #[case::a_line_break(&[Piece::Text("5\n7")], "5\u{E000}7")]
    #[case::a_tab(&[Piece::Text("5\t7")], "5\u{E000}7")]
    #[case::the_hangul_filler(&[Piece::Text("5\u{3164}7")], "5\u{E000}7")]
    #[case::the_leading_filler(&[Piece::Text("5\u{115F}7")], "5\u{E000}7")]
    #[case::the_halfwidth_filler(&[Piece::Text("5\u{FFA0}7")], "5\u{E000}7")]
    #[case::the_vowel_filler(&[Piece::Text("5\u{1160}7")], "5\u{E000}7")]
    #[case::a_line_separator(&[Piece::Text("5\u{2028}7\u{2029}")], "5\u{E000}7\u{E000}")]
    #[case::a_soft_hyphen(&[Piece::Text("5\u{AD}7")], "5\u{E000}7")]
    #[case::a_vowel_separator(&[Piece::Text("5\u{180E}7")], "5\u{E000}7")]
    #[case::a_control_character(&[Piece::Text("5\u{1}7\u{7F}")], "5\u{E000}7\u{E000}")]
    #[case::no_width_in_an_own_font(&[Piece::Masked("1\u{200B}")], "\u{E000}\u{E000}")]
    #[case::no_width_behind_a_code_that_hides(&[Piece::Text("§k1\u{200B}")], "\u{E000}\u{E000}")]
    #[case::an_invisible_character(&[Piece::Text("Mon\u{200B}ey")], "Money")]
    #[case::a_direction_override(&[Piece::Text("\u{202E}Money")], "\u{E000}Money")]
    #[case::spaces_stay(&[Piece::Text("  Money  ")], "  Money  ")]
    #[case::nothing(&[], "")]
    fn a_text_is_joined_and_cleaned_and_its_icons_marked(
        #[case] pieces: &[Piece<'_>],
        #[case] text: &str,
    ) {
        let joined: HudText = pieces.iter().copied().collect();

        assert_eq!(joined.as_str(), text);
        assert!(!joined.is_cut());
    }

    /// Each may change the order in which a player reads what's around it.
    #[rstest]
    fn a_character_that_turns_the_text_is_an_icon(
        #[values(
            '\u{61C}', '\u{200E}', '\u{200F}', '\u{202A}', '\u{202B}', '\u{202C}', '\u{202D}',
            '\u{202E}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'
        )]
        turning: char,
    ) {
        let text: HudText = [Piece::Text(&format!("1{turning}5"))].into_iter().collect();

        assert_eq!(text.as_str(), "1\u{E000}5");
    }

    #[rstest]
    #[case::at_the_bound(HudText::MAX_CHARS, HudText::MAX_CHARS, false)]
    #[case::beyond_it(HudText::MAX_CHARS + 1, HudText::MAX_CHARS, true)]
    fn a_text_is_cut_at_its_bound_and_says_so(
        #[case] sent: usize,
        #[case] kept: usize,
        #[case] cut: bool,
    ) {
        for piece in [Piece::Text("\u{1F600}"), Piece::Masked("a"), Piece::Drawn] {
            let text: HudText = std::iter::repeat_n(piece, sent).collect();

            assert_eq!(text.as_str().chars().count(), kept, "{piece:?}");
            assert_eq!(text.is_cut(), cut, "{piece:?}");
        }
    }

    #[test]
    fn nothing_goes_behind_a_cut_text() {
        let mut text: HudText = [Piece::Text("Money 1")].into_iter().collect();

        text.cut();
        text.push(Piece::Text("50"));

        assert_eq!(text.as_str(), "Money 1");
        assert!(text.is_cut());
    }

    #[rstest]
    #[case::trimmed("  5M  ", "5M", true)]
    #[case::icons_together("\u{E000}\u{E000} Gold", "\u{25A1} Gold", true)]
    #[case::icons_apart("\u{E000} 1\u{E000}", "\u{25A1} 1\u{25A1}", true)]
    #[case::nothing(" ", "", true)]
    #[case::as_long_as_it_may_be("12345", "12345", true)]
    #[case::too_long("123456", "12345", false)]
    fn a_text_is_given_out_bounded_with_its_icons_as_boxes(
        #[case] text: &str,
        #[case] given: &str,
        #[case] whole: bool,
    ) {
        assert_eq!(
            shown(text, 5.max(given.chars().count())),
            (ServerText::clean(given, 64), whole)
        );
    }

    fn piece() -> impl Strategy<Value = (u8, String)> {
        let text = prop_oneof![
            ".{0,40}",
            proptest::collection::vec(
                prop::sample::select(vec![
                    '§', '1', I, '\u{F8FF}', '\u{202E}', '\u{200B}', ' ', 'k', 'r', '\t',
                    '\u{3164}'
                ]),
                0..300,
            )
            .prop_map(String::from_iter),
        ];
        (0..3_u8, text)
    }

    proptest! {
        #[test]
        fn any_text_is_clean_and_bounded(pieces in proptest::collection::vec(piece(), 0..8)) {
            let text: HudText = pieces
                .iter()
                .map(|(kind, text)| match kind {
                    0 => Piece::Text(text),
                    1 => Piece::Masked(text),
                    _ => Piece::Drawn,
                })
                .collect();

            prop_assert!(text.as_str().chars().count() <= HudText::MAX_CHARS);
            prop_assert!(text.as_str().chars().all(|c| c == I || !is_private_use(c)));
            let cleaned_again = ServerText::clean(text.as_str(), usize::MAX);
            prop_assert_eq!(cleaned_again.as_str(), text.as_str());

            let (given, _) = shown(text.as_str(), 20);
            prop_assert!(given.as_str().chars().count() <= 20);
            prop_assert!(!given.as_str().chars().any(is_private_use));
        }
    }
}
