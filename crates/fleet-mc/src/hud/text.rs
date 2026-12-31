//! [`hud_text`]: a text a server draws, taken apart into the pieces a player
//! sees, within a fixed budget.
//!
//! The session's other texts go through `events::render`, which drops what
//! has no letters and says nothing of a style. A value is read from these, so
//! an icon has to stay where it stands: `1<icon>5` is not 15, and a digit in a
//! font of the server's own is whatever its resource pack draws for it
//! ([`Piece`]). Nor does a player read an obfuscated digit, or one that's
//! struck through, as what it says.
//!
//! - **A part has its parent's style until it names its own,** each of the
//!   three by itself. azalea keeps a style as it was sent, so the walk hands
//!   it down. It makes styles of the formatting codes in a text too, but for
//!   an owner's name, a bare argument and a template: there the codes are
//!   fleet-core's to read ([`HudText`]). Behind such a style of its own a
//!   colour doesn't end what an earlier code began, as it does in the game:
//!   what a player would read there is an icon here.
//! - **Two things azalea takes out of a text before this sees it, without a
//!   trace:** it knows a code by its small letter only and drops a capital one
//!   with its two characters, so `§K12` reaches fleet-mc as plain digits that
//!   a player sees as noise; and with `§#` it takes the six characters behind
//!   it, which the game draws.
//! - **What isn't text is an icon:** a sprite, a player's head, a key's name,
//!   and the scores, selectors and NBT a server left unresolved. A number with
//!   decimals among a translation's arguments is one too: azalea narrows it as
//!   it reads it, and the game writes it otherwise than Rust does.
//! - **A translation is put together as the game does it,** from the English
//!   text of its key, else the server's fallback, else the key. A template the
//!   game refuses (a `%` of another kind, an argument that isn't there) shows
//!   as it is, arguments left out.
//! - **By reference, with a stack of its own,** and at most [`MAX_COST`] of
//!   work: a translation that repeats its argument, nested a few levels deep,
//!   would grow as a power. A text the budget ends says that it goes on
//!   ([`HudText::cut`]), and nothing is read from it for certain.

use azalea::FormattedText;
use azalea::chat::component::translatable::{PrimitiveOrComponent, TranslatableComponent};
use azalea::chat::style::Style;
use fleet_core::hud::{HudText, Piece};

/// The most work one text takes: a component is 1, a text or a template its
/// bytes. A sidebar's line needs a hundredth of it.
const MAX_COST: usize = 16_384;

/// `from` as a player sees it, for the board.
pub(super) fn hud_text(from: &FormattedText) -> HudText {
    let mut walk = Walk {
        text: HudText::default(),
        left: MAX_COST,
        stack: vec![Step::Component(from, Look::default())],
    };
    // Nothing goes behind a text that's cut.
    while !walk.text.is_cut()
        && let Some(step) = walk.stack.pop()
    {
        walk.take(step);
    }
    walk.text
}

/// What of a text's style says whether a player reads it as it's written; the
/// game's own letters, plainly drawn, without any.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Look<'a> {
    /// The font, as the server names it.
    font: Option<&'a str>,
    is_obfuscated: bool,
    is_struck_through: bool,
}

impl<'a> Look<'a> {
    /// How a part with `style` looks inside a text that looks like this.
    pub(super) fn with(self, style: &'a Style) -> Self {
        Self {
            font: style.font.as_deref().or(self.font),
            is_obfuscated: style.obfuscated.unwrap_or(self.is_obfuscated),
            is_struck_through: style.strikethrough.unwrap_or(self.is_struck_through),
        }
    }

    /// Whether a player reads the text as what it says.
    pub(super) fn is_read_as_written(self) -> bool {
        let is_the_games_font = self.font.is_none_or(|font| {
            let name = font.strip_prefix("minecraft:").unwrap_or(font);
            matches!(name, "default" | "uniform")
        });
        is_the_games_font && !self.is_obfuscated && !self.is_struck_through
    }
}

/// What's left to walk, innermost last, each in the look around it.
enum Step<'a> {
    /// A component, then its siblings.
    Component(&'a FormattedText, Look<'a>),
    /// The siblings that aren't walked yet.
    Siblings(core::slice::Iter<'a, FormattedText>, Look<'a>),
    /// The rest of a translation.
    Parts(std::vec::IntoIter<Part<'a>>, Look<'a>),
}

/// A part of a translation.
#[derive(Clone, Copy)]
enum Part<'a> {
    /// Of its template.
    Text(&'a str),
    Argument(&'a PrimitiveOrComponent),
}

/// One text on its way to the board.
struct Walk<'a> {
    text: HudText,
    /// What's left of [`MAX_COST`].
    left: usize,
    stack: Vec<Step<'a>>,
}

impl<'a> Walk<'a> {
    fn take(&mut self, step: Step<'a>) {
        match step {
            Step::Component(component, look) => self.component(component, look),
            Step::Siblings(mut siblings, look) => {
                if let Some(next) = siblings.next() {
                    self.stack.push(Step::Siblings(siblings, look));
                    self.stack.push(Step::Component(next, look));
                }
            }
            Step::Parts(mut parts, look) => {
                if let Some(next) = parts.next() {
                    self.stack.push(Step::Parts(parts, look));
                    self.part(next, look);
                }
            }
        }
    }

    fn component(&mut self, component: &'a FormattedText, around: Look<'a>) {
        if !self.pays(1) {
            return;
        }
        let base = component.get_base();
        let look = around.with(&base.style);
        self.stack.push(Step::Siblings(base.siblings.iter(), look));
        match component {
            FormattedText::Text(text) => self.write(&text.text, look),
            FormattedText::Translatable(translation) => self.translation(translation, look),
            FormattedText::Keybind(_)
            | FormattedText::Score(_)
            | FormattedText::Selector(_)
            | FormattedText::Nbt(_)
            | FormattedText::Object(_) => self.text.push(Piece::Drawn),
        }
    }

    fn translation(&mut self, translation: &'a TranslatableComponent, look: Look<'a>) {
        let template = azalea_language::get(&translation.key)
            .or(translation.fallback.as_deref())
            .unwrap_or(&translation.key);
        if !self.pays(template.len()) {
            return;
        }
        if let Some(parts) = parts(template, &translation.args) {
            self.stack.push(Step::Parts(parts.into_iter(), look));
        } else {
            self.write(template, look);
        }
    }

    fn part(&mut self, part: Part<'a>, look: Look<'a>) {
        match part {
            Part::Text(text) => self.write(text, look),
            Part::Argument(PrimitiveOrComponent::FormattedText(component)) => {
                self.stack.push(Step::Component(component, look));
            }
            Part::Argument(PrimitiveOrComponent::String(text)) => self.write(text, look),
            Part::Argument(PrimitiveOrComponent::Float(_) | PrimitiveOrComponent::Double(_)) => {
                self.text.push(Piece::Drawn);
            }
            Part::Argument(
                whole @ (PrimitiveOrComponent::Short(_)
                | PrimitiveOrComponent::Integer(_)
                | PrimitiveOrComponent::Long(_)
                | PrimitiveOrComponent::Boolean(_)),
            ) => self.write(&whole.to_string(), look),
        }
    }

    /// Puts `text` behind the others, as much of it as the budget has.
    fn write(&mut self, text: &str, look: Look<'_>) {
        let within = text.get(..text.floor_char_boundary(self.left));
        let within = within.unwrap_or_default();
        self.text.push(if look.is_read_as_written() {
            Piece::Text(within)
        } else {
            Piece::Masked(within)
        });
        self.pays(text.len());
    }

    /// Whether the budget has `cost` left, which it hasn't afterwards.
    /// Without it the text goes on where it ends here.
    fn pays(&mut self, cost: usize) -> bool {
        let left = self.left.checked_sub(cost);
        if left.is_none() {
            self.text.cut();
        }
        self.left = left.unwrap_or_default();
        left.is_some()
    }
}

/// `template` with its arguments in their places, or `None` for one the game
/// refuses.
fn parts<'a>(template: &'a str, arguments: &'a [PrimitiveOrComponent]) -> Option<Vec<Part<'a>>> {
    let mut parts = Vec::new();
    let mut in_order = arguments.iter();
    let mut rest = template;
    while let Some((before, behind)) = rest.split_once('%') {
        parts.push(Part::Text(before));
        if let Some(behind) = behind.strip_prefix('%') {
            parts.push(Part::Text("%"));
            rest = behind;
        } else if let Some(behind) = behind.strip_prefix('s') {
            parts.push(Part::Argument(in_order.next()?));
            rest = behind;
        } else {
            let (number, behind) = behind.split_once("$s")?;
            let is_number = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
            let index = is_number
                .then(|| number.parse::<usize>().ok())?
                .and_then(|number| number.checked_sub(1))?;
            parts.push(Part::Argument(arguments.get(index)?));
            rest = behind;
        }
    }
    parts.push(Part::Text(rest));
    Some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use azalea::Identifier;
    use azalea::chat::component::{
        base::BaseComponent,
        keybind::KeybindComponent,
        nbt::NbtComponent,
        object::{ObjectComponent, ObjectInfo},
        selector::SelectorComponent,
        text::TextComponent,
    };
    use rstest::rstest;

    /// Server text from its JSON form.
    fn text(json: &str) -> FormattedText {
        serde_json::from_str(json).unwrap()
    }

    fn shown(json: &str) -> String {
        let shown = hud_text(&text(json));
        assert!(!shown.is_cut(), "{json}");
        shown.as_str().replace(HudText::ICON, "#")
    }

    #[rstest]
    #[case::plain(r#""Money 5M""#, "Money 5M")]
    #[case::in_parts(
        r#"{"text":"Mon","extra":["ey ",{"text":"5","extra":["M"]}]}"#,
        "Money 5M"
    )]
    #[case::with_codes(r#""§6§lMoney §r5M""#, "Money 5M")]
    #[case::an_icon_of_a_pack(r#"{"text":"\uE123","extra":[" Money"]}"#, "# Money")]
    #[case::nothing(r#""""#, "")]
    fn a_text_is_its_parts_joined(#[case] json: &str, #[case] seen: &str) {
        assert_eq!(shown(json), seen);
    }

    /// Only a resource pack says what a font draws.
    #[rstest]
    #[case::a_font(r#"{"text":"51","font":"example:digits"}"#, "##")]
    #[case::the_games_other_letters(r#"{"text":"51","font":"minecraft:alt"}"#, "##")]
    #[case::handed_down(r#"{"text":"5","font":"example:digits","extra":["1"]}"#, "##")]
    #[case::not_to_the_side(
        r#"{"text":"","extra":[{"text":"5","font":"example:digits"},"1"]}"#,
        "#1"
    )]
    #[case::taken_back(
        r#"{"text":"5","font":"example:digits","extra":[{"text":"1","font":"minecraft:default"}]}"#,
        "#1"
    )]
    #[case::the_games_own(r#"{"text":"51","font":"minecraft:default"}"#, "51")]
    #[case::without_its_namespace(r#"{"text":"51","font":"default"}"#, "51")]
    #[case::the_games_unicode_font(r#"{"text":"51","font":"minecraft:uniform"}"#, "51")]
    #[case::into_a_translation(
        r#"{"translate":"t.x","fallback":"a%s","with":["5",{"text":"1"}],"font":"example:digits"}"#,
        "##"
    )]
    fn a_character_in_a_servers_own_font_is_an_icon(#[case] json: &str, #[case] seen: &str) {
        assert_eq!(shown(json), seen);
    }

    /// An obfuscated text is drawn as other characters all the time, and one
    /// that's struck through is what no longer holds.
    #[rstest]
    #[case::obfuscated(
        r#"{"text":"Money ","extra":[{"text":"00","obfuscated":true}]}"#,
        "Money ##"
    )]
    #[case::struck_through(
        r#"{"text":"Money ","extra":[{"text":"50","strikethrough":true}," 40"]}"#,
        "Money ## 40"
    )]
    #[case::an_obfuscating_code(r#""Money §k12""#, "Money ##")]
    #[case::a_striking_code(r#""Money §m12""#, "Money ##")]
    #[case::handed_down(r#"{"text":"1","obfuscated":true,"extra":["2",{"text":"3"}]}"#, "###")]
    #[case::a_striking_style_handed_down(
        r#"{"text":"1","strikethrough":true,"extra":["2"]}"#,
        "##"
    )]
    #[case::taken_back(
        r#"{"text":"1","obfuscated":true,"extra":[{"text":"2","obfuscated":false}]}"#,
        "#2"
    )]
    #[case::a_striking_style_taken_back(
        r#"{"text":"1","strikethrough":true,"extra":[{"text":"2","strikethrough":false}]}"#,
        "#2"
    )]
    #[case::one_of_two_taken_back(
        r#"{"text":"1","strikethrough":true,"obfuscated":true,"extra":[{"text":"2","obfuscated":false}]}"#,
        "##"
    )]
    #[case::a_reset(r#""§k1§r2§m3§r4""#, "#2#4")]
    #[case::a_reset_in_an_obfuscated_text(r#"{"text":"1§r2","obfuscated":true}"#, "##")]
    #[case::said_of_a_font_too(
        r#"{"text":"1","font":"example:digits","extra":[{"text":"2","obfuscated":false}]}"#,
        "##"
    )]
    #[case::into_a_translation(
        r#"{"translate":"t.x","fallback":"a%s","with":["5",{"text":"1"}],"obfuscated":true}"#,
        "##"
    )]
    #[case::a_code_in_a_template(r#"{"translate":"t.x","fallback":"§k1%s2","with":["3"]}"#, "#32")]
    #[case::a_code_in_an_argument(r#"{"translate":"t.x","fallback":"1%s2","with":["§k3"]}"#, "1#2")]
    #[case::a_code_in_a_key(r#"{"translate":"§k12"}"#, "##")]
    fn a_text_a_player_doesnt_read_as_written_is_icons(#[case] json: &str, #[case] seen: &str) {
        assert_eq!(shown(json), seen);
    }

    fn text_of(name: &str) -> String {
        name.to_owned()
    }

    /// Whatever stands in a text without letters of its own keeps its place,
    /// and what follows it.
    #[rstest]
    #[case::a_key(FormattedText::Keybind(KeybindComponent {
        keybind: text_of("key.jump"),
        base: BaseComponent::default(),
    }))]
    #[case::a_score(text(r#"{"score":{"name":"AfkBot1","objective":"money"}}"#))]
    #[case::a_selector(FormattedText::Selector(SelectorComponent::default()))]
    #[case::an_nbt_value(FormattedText::Nbt(NbtComponent {
        nbt: text_of("Health"),
        interpret: false,
        plain: false,
        separator: None,
        base: BaseComponent::default(),
    }))]
    #[case::a_sprite(FormattedText::Object(ObjectComponent {
        object: ObjectInfo::Atlas {
            atlas: None,
            sprite: Identifier::new("minecraft:item/emerald"),
        },
        fallback: None,
        base: BaseComponent::default(),
    }))]
    fn what_has_no_letters_is_an_icon_where_it_stands(#[case] mut part: FormattedText) {
        part.get_base_mut().siblings.push("0".into());
        let mut whole = TextComponent::new("1");
        whole.base.siblings = vec![part, "5".into()];

        let seen = hud_text(&FormattedText::Text(whole));

        assert_eq!(seen.as_str(), format!("1{}05", HudText::ICON));
    }

    /// The bare texts among a translation's arguments are in its font too.
    #[test]
    fn a_code_in_a_bare_argument_masks_it_alone() {
        let arguments = vec![PrimitiveOrComponent::String("§k51".to_owned())];
        let translation = TranslatableComponent::with_fallback(
            "t.x".to_owned(),
            Some("5%s7".to_owned()),
            arguments,
        );

        let seen = hud_text(&FormattedText::Translatable(translation));

        assert_eq!(seen.as_str().replace(HudText::ICON, "#"), "5##7");
    }

    #[test]
    fn a_bare_argument_in_a_servers_own_font_is_an_icon() {
        let arguments = vec![PrimitiveOrComponent::String("51".to_owned())];
        let mut translation = TranslatableComponent::with_fallback(
            "t.x".to_owned(),
            Some("5%s".to_owned()),
            arguments,
        );
        translation.base.style.font = Some("example:digits".to_owned());

        let seen = hud_text(&FormattedText::Translatable(translation));

        assert_eq!(seen.as_str(), HudText::ICON.to_string().repeat(3));
    }

    #[rstest]
    #[case::in_order(r#""fallback":"%s: %s","with":["Money","5M"]"#, "Money: 5M")]
    #[case::by_number(r#""fallback":"%2$s %1$s %s","with":["5M","Money"]"#, "Money 5M 5M")]
    #[case::a_component(r#""fallback":"[%s]","with":[{"text":"5","extra":["M"]}]"#, "[5M]")]
    #[case::a_percent_sign(r#""fallback":"%s%%","with":["50"]"#, "50%")]
    #[case::a_whole_number(r#""fallback":"%s","with":[1500000]"#, "1500000")]
    #[case::with_siblings(r#""fallback":"Money ","extra":["5M"]"#, "Money 5M")]
    #[case::the_key(r#""with":["5M"]"#, "t.x")]
    fn a_translation_is_put_together_as_the_game_does_it(#[case] rest: &str, #[case] seen: &str) {
        assert_eq!(shown(&format!(r#"{{"translate":"t.x",{rest}}}"#)), seen);
    }

    #[test]
    fn a_translation_the_game_knows_is_in_english() {
        assert_eq!(
            shown(r#"{"translate":"multiplayer.player.joined","with":["AfkBot2"]}"#),
            "AfkBot2 joined the game"
        );
    }

    /// The game shows the template of one it can't put together.
    #[rstest]
    #[case::another_kind("50% off %s")]
    #[case::a_number_kind("%d")]
    #[case::the_last_character("%s 5%")]
    #[case::an_argument_that_isnt_there("%s 5%s")]
    #[case::one_beyond_the_last("%2$s")]
    #[case::the_one_before_the_first("%0$s")]
    #[case::without_its_end("%1$")]
    #[case::a_number_beyond_all("%99999999999999999999999$s")]
    #[case::a_number_with_a_sign("%+1$s")]
    fn a_template_the_game_refuses_shows_as_it_is(#[case] template: &str) {
        let json =
            format!(r#"{{"translate":"t.x","fallback":"{template}","with":["1"],"extra":["!"]}}"#);

        assert_eq!(shown(&json), format!("{template}!"));
    }

    /// The game writes 15 million as `1.5E7`, and azalea has only the nearest
    /// `f32`.
    #[test]
    fn a_number_with_decimals_among_the_arguments_is_an_icon() {
        assert_eq!(
            shown(r#"{"translate":"t.x","fallback":"Money %s","with":[1234567.89]}"#),
            "Money #"
        );
    }

    /// A formatting code is one inside a part alone: a template's part ends at
    /// a placeholder.
    #[test]
    fn a_code_split_by_a_placeholder_is_none() {
        assert_eq!(
            shown(r#"{"translate":"t.x","fallback":"Money 1§%s","with":["50M"]}"#),
            "Money 150M"
        );
    }

    // --- The budget ---

    /// A translation that repeats its argument four times, nested `depth`
    /// deep around `innermost`: it grows as 4^depth.
    fn nested(depth: usize, innermost: &str) -> String {
        (0..depth).fold(serde_json::to_string(innermost).unwrap(), |inner, _| {
            format!(r#"{{"translate":"t","fallback":"%1$s%1$s%1$s%1$s","with":[{inner}]}}"#)
        })
    }

    #[rstest]
    #[case::of_a_text(nested(12, "x"), HudText::MAX_CHARS)]
    #[case::of_nothing(nested(12, ""), 0)]
    #[case::of_codes(nested(4, &"§a".repeat(5_000)), 0)]
    #[case::of_arguments(
        format!(r#"{{"translate":"t","fallback":"{}","with":[""]}}"#, "%1$s".repeat(5_000)),
        0
    )]
    #[case::of_parts(
        format!(
            r#"{{"translate":"t","fallback":"%1$s%1$s%1$s%1$s","with":[{{"text":"","extra":[{}]}}]}}"#,
            vec![r#"{"text":""}"#; 5_000].join(",")
        ),
        0
    )]
    fn a_text_that_grows_as_a_power_ends_at_the_budget_and_says_so(
        #[case] json: String,
        #[case] chars: usize,
    ) {
        let shown = hud_text(&text(&json));

        assert!(shown.is_cut());
        assert_eq!(shown.as_str().chars().count(), chars);
    }

    #[test]
    fn a_long_text_is_cut_where_the_board_cuts_it() {
        let shown = hud_text(&FormattedText::from("5".repeat(100_000)));

        assert!(shown.is_cut());
        assert_eq!(shown.as_str(), "5".repeat(HudText::MAX_CHARS));
    }

    /// The deepest texts azalea reads nest hundreds of levels; the walk takes
    /// none of the thread's stack for them.
    #[test]
    fn a_text_nested_deeper_than_a_thread_goes_is_walked() {
        let mut deep = FormattedText::from("x");
        for _ in 0..5_000 {
            let mut parent = TextComponent::new("");
            parent.base.siblings.push(deep);
            deep = FormattedText::Text(parent);
        }

        let shown = hud_text(&deep);

        assert_eq!(shown.as_str(), "x");
        // Dropping it would recurse as deep; that's azalea's own affair.
        core::mem::forget(deep);
    }

    #[test]
    fn a_text_of_exactly_the_budget_is_whole() {
        let codes = "§a".repeat((MAX_COST - 1) / 3);
        let mut whole = TextComponent::new("");
        codes.clone_into(&mut whole.text);
        let mut over = whole.clone();
        over.text.push_str("§a");

        assert!(!hud_text(&FormattedText::Text(whole)).is_cut());
        assert!(hud_text(&FormattedText::Text(over)).is_cut());
    }
}
