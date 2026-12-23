//! Text components as JSON, flattened into the pieces a player would see, and their shapes
//! with everything private taken out.

use std::{collections::BTreeSet, fmt::Write as _, rc::Rc};

use serde_json::Value;

use crate::letters::{plain_letter, searched};

/// A component nested deeper than this, or longer than [`MAX_PIECES`], is cut: a server
/// chooses both.
const MAX_DEPTH: usize = 64;
const MAX_PIECES: usize = 8192;

/// One thing a player would see.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Char(char),
    /// Something without a text of its own here: a sprite, a key's name, a cut.
    Mark(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub what: What,
    /// The font it's drawn in, if the component names one.
    pub font: Option<Rc<str>>,
}

pub type Pieces = Vec<Piece>;

/// What a player would see of `component`, a text component as JSON.
pub fn flatten(component: &Value) -> Pieces {
    let mut out = Vec::new();
    walk(component, None, 0, &mut out);
    out
}

/// What a player would see of a plain name, a score's owner say: the client reads its `§`
/// codes as formatting and shows the rest.
pub fn flatten_name(name: &str) -> Pieces {
    let mut out = Vec::new();
    push_text(name, None, &mut out);
    out
}

fn push_text(text: &str, font: Option<&Rc<str>>, out: &mut Pieces) {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if out.len() >= MAX_PIECES {
            return;
        }
        if c == '§' {
            chars.next();
            continue;
        }
        out.push(Piece {
            what: What::Char(c),
            font: font.cloned(),
        });
    }
}

fn push_mark(mark: String, font: Option<&Rc<str>>, out: &mut Pieces) {
    if out.len() < MAX_PIECES {
        out.push(Piece {
            what: What::Mark(mark),
            font: font.cloned(),
        });
    }
}

fn walk(value: &Value, font: Option<&Rc<str>>, depth: usize, out: &mut Pieces) {
    if depth > MAX_DEPTH || out.len() >= MAX_PIECES {
        push_mark("cut".to_owned(), font, out);
        return;
    }
    match value {
        Value::String(text) => push_text(text, font, out),
        Value::Number(number) => push_text(&number.to_string(), font, out),
        Value::Bool(value) => push_text(&value.to_string(), font, out),
        Value::Array(list) => {
            // A list is its first component with the others as its children.
            let own = list.first().and_then(own_font);
            let font = own.as_ref().or(font);
            for value in list {
                walk(value, font, depth + 1, out);
            }
        }
        Value::Object(map) => {
            let own = own_font(value);
            let font = own.as_ref().or(font);
            let text = |key: &str| map.get(key).and_then(Value::as_str);
            if let Some(text) = text("text") {
                push_text(text, font, out);
            } else if let Some(key) = text("translate") {
                translate(key, text("fallback"), map.get("with"), font, depth, out);
            } else if let Some(key) = text("keybind") {
                push_mark(format!("keybind {key}"), font, out);
            } else if let Some(sprite) = text("sprite") {
                push_mark(format!("sprite {sprite}"), font, out);
            } else if map.contains_key("player") {
                push_mark("player head".to_owned(), font, out);
            } else if map.contains_key("score") {
                push_mark("score".to_owned(), font, out);
            } else if map.contains_key("selector") {
                push_mark("selector".to_owned(), font, out);
            } else if map.contains_key("nbt") {
                push_mark("nbt".to_owned(), font, out);
            }
            if let Some(Value::Array(children)) = map.get("extra") {
                for child in children {
                    walk(child, font, depth + 1, out);
                }
            }
        }
        Value::Null => {}
    }
}

fn own_font(value: &Value) -> Option<Rc<str>> {
    value.get("font").and_then(Value::as_str).map(Rc::from)
}

/// A translated text, in English. A key vanilla doesn't have (a resource pack's own) is marked,
/// with the fallback or the key itself behind it, which is what a client without the pack shows.
fn translate(
    key: &str,
    fallback: Option<&str>,
    with: Option<&Value>,
    font: Option<&Rc<str>>,
    depth: usize,
    out: &mut Pieces,
) {
    let known = azalea_language::get(key);
    if known.is_none() {
        push_mark("unknown translate key".to_owned(), font, out);
    }
    let template = known.or(fallback).unwrap_or(key);
    let empty = Vec::new();
    let with = with.and_then(Value::as_array).unwrap_or(&empty);
    let mut next = 0;
    let mut rest = template;
    while let Some(at) = rest.find('%') {
        push_text(&rest[..at], font, out);
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('%') {
            push_text("%", font, out);
            rest = after;
        } else if let Some(after) = rest.strip_prefix('s') {
            if let Some(argument) = with.get(next) {
                walk(argument, font, depth + 1, out);
            }
            next += 1;
            rest = after;
        } else if let Some((number, after)) = rest.split_once("$s")
            && let Ok(number) = number.parse::<usize>()
        {
            if let Some(argument) = number.checked_sub(1).and_then(|index| with.get(index)) {
                walk(argument, font, depth + 1, out);
            }
            rest = after;
        } else {
            push_text("%", font, out);
        }
    }
    push_text(rest, font, out);
}

/// The plain text of `pieces`, as the raw log holds it.
pub fn plain(pieces: &[Piece]) -> String {
    let mut out = String::new();
    for piece in pieces {
        match &piece.what {
            What::Char(c) => out.push(*c),
            What::Mark(mark) => {
                let _ = write!(out, "[{mark}]");
            }
        }
    }
    out
}

/// Top-level domains a server's address is likely to end in. Any other text with a dot in it
/// is a text ("Nr.Label"), unless it holds the server's own name.
const DOMAINS: &[&str] = &[
    "app", "at", "be", "biz", "ch", "cc", "club", "co", "com", "cz", "de", "dev", "dk", "es", "eu",
    "fi", "fr", "fun", "games", "gg", "gl", "host", "info", "io", "it", "land", "link", "live",
    "lol", "me", "mc", "net", "network", "nl", "no", "one", "online", "org", "pl", "play", "pro",
    "pw", "ru", "se", "shop", "site", "space", "store", "team", "tk", "to", "top", "tv", "uk",
    "us", "wiki", "world", "xyz", "zone",
];

/// What the summary must never show.
#[derive(Debug, Default)]
pub struct Redactor {
    /// The account's own name, lower-case.
    me: Vec<char>,
    /// Every other name the tab list held, lower-case.
    players: BTreeSet<String>,
    /// The server's host, lower-case, and the name in it ("example" in `mc.example.com`).
    host: Vec<char>,
    name: Vec<char>,
}

impl Redactor {
    /// For the account `me` on `host`; `players` are the names the tab list held.
    pub fn new<'a>(me: &str, host: &str, players: impl Iterator<Item = &'a str>) -> Self {
        let folded = |text: &str| text.chars().filter_map(searched).collect::<String>();
        let me = folded(me);
        let players = players
            // A Bedrock player's name carries a prefix, and some tab lists put spaces around it.
            .map(|name| folded(name.trim_matches(|c: char| !is_word(c))))
            .filter(|name| {
                (2..=16).contains(&name.chars().count())
                    && name.chars().all(is_word)
                    && name.chars().any(|c| c.is_ascii_alphabetic())
                    && *name != me
            })
            .collect();
        let host = folded(host.trim_end_matches('.'));
        let labels: Vec<&str> = host.split('.').collect();
        let is_ip = labels
            .iter()
            .all(|label| label.chars().all(|c| c.is_ascii_digit()));
        let name = match labels.as_slice() {
            _ if is_ip => "",
            [.., name, "co" | "com" | "net" | "org", _] => name,
            [.., name, _] | [name] => name,
            [] => "",
        };
        Self {
            me: me.chars().collect(),
            players,
            // A short name would be found inside ordinary words.
            name: if name.chars().count() >= 4 {
                name.chars().collect()
            } else {
                Vec::new()
            },
            host: if is_ip {
                Vec::new()
            } else {
                host.chars().collect()
            },
        }
    }

    /// The shape of `pieces`: digits as `0`, names, the server's address and identifiers as
    /// tokens, a letter of another form as the plain one, everything else that isn't printable
    /// Latin-1 as `[U+XXXX]`, and each font's name where it begins.
    pub fn shape(&self, pieces: &[Piece]) -> String {
        self.shapes(&[pieces]).concat()
    }

    /// The shapes of the parts of one line, with a name found even where it's split between
    /// two parts: its token is then in the part where it begins.
    pub fn shapes(&self, parts: &[&[Piece]]) -> Vec<String> {
        // The text as it's searched, and of each of its characters the piece it came from.
        let (mut text, mut from) = (Vec::new(), Vec::new());
        for (at, piece) in parts.iter().flat_map(|part| part.iter()).enumerate() {
            let c = match &piece.what {
                What::Char(c) => searched(*c),
                // A mark separates words.
                What::Mark(_) => Some('\0'),
            };
            if let Some(c) = c {
                text.push(c);
                from.push(at);
            }
        }
        let mut tokens = vec![None; parts.iter().map(|part| part.len()).sum()];
        for (first, last, token) in self.tokens(&text) {
            tokens[from[first]..=from[last]].fill(Some(""));
            tokens[from[first]] = Some(token);
        }
        let mut shapes = Vec::with_capacity(parts.len());
        let mut at = 0;
        for part in parts {
            let mut out = String::new();
            let mut font: Option<Rc<str>> = None;
            for piece in *part {
                let token = tokens.get(at).copied().flatten();
                at += 1;
                if token == Some("") {
                    continue;
                }
                if piece.font != font {
                    match &piece.font {
                        Some(name) => {
                            let _ = write!(out, "{{font {}}}", self.name_shape(name));
                        }
                        None => out.push_str("{font default}"),
                    }
                    font.clone_from(&piece.font);
                }
                match (&piece.what, token) {
                    (_, Some(token)) => out.push_str(token),
                    (What::Char(c), None) => push_char(*c, &mut out),
                    (What::Mark(mark), None) => {
                        let _ = write!(out, "[{}]", self.name_shape(mark));
                    }
                }
            }
            shapes.push(out);
        }
        shapes
    }

    /// The shape of an identifier: an objective's or a font's name.
    pub fn name_shape(&self, name: &str) -> String {
        let pieces: Pieces = name
            .chars()
            .map(|c| Piece {
                what: What::Char(c),
                font: None,
            })
            .collect();
        self.shape(&pieces)
    }

    /// What is taken out of `text`, as `searched` gives it: the first and the last character, and
    /// the token in their place.
    fn tokens(&self, text: &[char]) -> Vec<(usize, usize, &'static str)> {
        let mut taken = vec![false; text.len()];
        let mut tokens = Vec::new();
        let mut mark = |from: usize, to: usize, token: &'static str| {
            if !taken[from..to].contains(&true) {
                taken[from..to].fill(true);
                tokens.push((from, to - 1, token));
            }
        };
        for (from, to) in runs(text, |c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
            let (from, to) = trimmed(text, from, to);
            if self.is_address(&text[from..to]) {
                mark(from, to, "<address>");
            }
        }
        for (from, to) in runs(text, |c| c.is_ascii_hexdigit() || c == '-') {
            let word = &text[from..to];
            let hex = word.iter().filter(|c| **c != '-').count();
            let digits = word.iter().filter(|c| c.is_ascii_digit()).count();
            if hex >= 8 && digits >= 1 && digits < hex {
                mark(from, to, "<id>");
            }
        }
        find_all(text, &self.me, |from, to| mark(from, to, "<me>"));
        for (from, to) in runs(text, is_word) {
            let word: String = text[from..to].iter().collect();
            if self.players.contains(&word) {
                mark(from, to, "<player>");
            }
        }
        find_all(text, &self.name, |from, to| mark(from, to, "<server>"));
        tokens
    }

    /// Whether `word`, letters, digits, dots and dashes, is an address: it's the server's, or
    /// it ends as one does.
    fn is_address(&self, word: &[char]) -> bool {
        let text: String = word.iter().collect();
        let labels: Vec<&str> = text.split('.').collect();
        let [.., _, last] = labels.as_slice() else {
            return false;
        };
        labels.iter().all(|label| !label.is_empty())
            && last.chars().all(|c| c.is_ascii_alphabetic())
            && (DOMAINS.contains(last)
                || word == self.host.as_slice()
                || (!self.name.is_empty()
                    && word
                        .windows(self.name.len())
                        .any(|part| part == self.name.as_slice())))
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The longest runs of characters `of` holds for, as ranges.
fn runs(text: &[char], of: impl Fn(char) -> bool) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = None;
    for (at, c) in text.iter().chain(std::iter::once(&'\0')).enumerate() {
        match (of(*c), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                found.push((from, at));
                start = None;
            }
            _ => {}
        }
    }
    found
}

/// The range without dots and dashes at its ends: a sentence's full stop is no address's.
fn trimmed(text: &[char], mut from: usize, mut to: usize) -> (usize, usize) {
    while from < to && matches!(text[from], '.' | '-') {
        from += 1;
    }
    while from < to && matches!(text[to - 1], '.' | '-') {
        to -= 1;
    }
    (from, to)
}

fn find_all(text: &[char], needle: &[char], mut found: impl FnMut(usize, usize)) {
    if needle.is_empty() {
        return;
    }
    for (at, part) in text.windows(needle.len()).enumerate() {
        if part == needle {
            found(at, at + needle.len());
        }
    }
}

fn push_char(c: char, out: &mut String) {
    let c = plain_letter(c).unwrap_or(c);
    let code = u32::from(c);
    match c {
        // A backtick would end the summary's code span.
        '`' => out.push_str("[U+0060]"),
        _ if c.is_ascii_digit() || (code <= 0xFF && c.is_numeric()) => out.push('0'),
        // The other raised digits, whose first three are Latin-1's.
        '\u{2070}'..='\u{2079}' if c.is_numeric() => out.push('0'),
        ' '..='~' => out.push(c),
        '\u{A1}'..='\u{FF}' if c != '\u{AD}' => out.push(c),
        // Five sets of ten that don't begin at a round place: two places tell of the digit.
        '\u{1D7CE}'..='\u{1D7FF}' => out.push_str("[U+1D7xx]"),
        // A digit of another script, or a small one: its last place would tell which.
        _ if c.is_numeric() => {
            let _ = write!(out, "[U+{:03X}x]", code >> 4);
        }
        _ => {
            let _ = write!(out, "[U+{code:04X}]");
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn redactor() -> Redactor {
        Redactor::new(
            "AfkBot1",
            "mc.example.com",
            ["Other_Player", ".Bedrock7", "0001", "Kit"].into_iter(),
        )
    }

    fn shape(component: Value) -> String {
        redactor().shape(&flatten(&component))
    }

    /// Every text that doesn't come out as it should: all of them, not the first alone.
    fn check(redactor: &Redactor, cases: &[(&str, &str)]) {
        let wrong: Vec<String> = cases
            .iter()
            .map(|(text, shape)| (text, shape, redactor.shape(&flatten(&json!(text)))))
            .filter(|(_, shape, shown)| **shape != shown)
            .map(|(text, shape, shown)| format!("{text}: {shown}, not {shape}"))
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn digits_become_zeros_and_the_rest_of_a_value_stays() {
        assert_eq!(shape(json!("Label 123,45M")), "Label 000,00M");
        assert_eq!(shape(json!("x² ½ ①")), "x0 0 [U+246x]");
    }

    #[test]
    fn a_glyph_shows_its_code_point_and_its_font() {
        assert_eq!(
            shape(
                json!({"text": "", "extra": [{"text": "\u{e001}", "font": "example:hud"}, " Label 7"]})
            ),
            "{font <server>:hud}[U+E001]{font default} Label 0"
        );
    }

    #[test]
    fn a_font_is_inherited_by_children_and_by_a_lists_rest() {
        assert_eq!(
            shape(json!({"text": "a", "font": "x:y", "extra": ["b"]})),
            "{font x:y}ab"
        );
        assert_eq!(
            shape(json!([{"text": "a", "font": "x:y"}, "b"])),
            "{font x:y}ab"
        );
    }

    #[test]
    fn names_are_taken_out_wherever_they_stand() {
        assert_eq!(shape(json!("Hi afkbot1!")), "Hi <me>!");
        assert_eq!(shape(json!("xAfkBot1x")), "x<me>x");
        assert_eq!(shape(json!("[VIP] other_player")), "[VIP] <player>");
        assert_eq!(
            shape(json!(".Bedrock7 Kit Kitchen")),
            ".<player> <player> Kitchen"
        );
        // Split between colours, as a gradient writes it.
        assert_eq!(
            shape(json!({"text": "Afk", "extra": [{"text": "Bot1", "color": "red"}]})),
            "<me>"
        );
    }

    #[test]
    fn a_name_split_between_two_parts_is_found() {
        let (prefix, name) = (flatten(&json!("» Afk")), flatten_name("§aBot1§r x"));
        assert_eq!(redactor().shapes(&[&prefix, &name]), ["» <me>", " x"]);
    }

    #[test]
    fn the_servers_address_and_name_are_taken_out() {
        assert_eq!(shape(json!("play.example.com")), "<address>");
        assert_eq!(
            shape(json!("Shop: www.other-server.net.")),
            "Shop: <address>."
        );
        assert_eq!(shape(json!("EXAMPLE-Network")), "<server>-Network");
        assert_eq!(shape(json!("Nr.Label 1.5 0.5Mio")), "Nr.Label 0.0 0.0Mio");
    }

    /// Servers like small capitals for their address. Each such letter is one letter in the
    /// Unicode tables, so its code point hides nothing.
    #[test]
    fn names_and_addresses_are_found_in_letters_of_another_form() {
        check(
            &redactor(),
            &[
                ("ᴘʟᴀʏ.ᴇxᴀᴍᴘʟᴇ.ᴄᴏᴍ", "<address>"),
                ("» ᴇxᴀᴍᴘʟᴇ «", "» <server> «"),
                ("ᴀꜰᴋʙᴏᴛ1: 5", "<me>: 0"),
                ("ᴏᴛʜᴇʀ_ᴘʟᴀʏᴇʀ", "<player>"),
                ("ｐｌａｙ．ｅｘａｍｐｌｅ．ｃｏｍ", "<address>"),
                ("ＡｆｋＢｏｔ１", "<me>"),
                ("𝐀𝐟𝐤𝐁𝐨𝐭𝟏", "<me>"),
                ("𝓔𝔁𝓪𝓶𝓹𝓵𝓮", "<server>"),
                ("ⓔⓧⓐⓜⓟⓛⓔ", "<server>"),
                ("ᵉˣᵃᵐᵖˡᵉ", "<server>"),
                // Many write the small capitals of f and s with these Cyrillic letters.
                ("ᴀғᴋʙᴏᴛ1", "<me>"),
                ("ᴏᴛʜᴇʀ-ѕᴇʀᴠᴇʀ.ɴᴇᴛ", "<address>"),
                ("Éxàmplë", "<server>"),
                // Characters that take no room, inside the word.
                ("play.exam\u{200b}ple.c\u{2060}om", "<address>"),
                ("A\u{301}fkBot1", "<me>"),
            ],
        );
    }

    #[test]
    fn a_letter_of_another_form_is_shown_as_the_plain_one() {
        let (small, capital) = ("abcdefghijklmnopqrstuvwxyz", "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
        check(
            &Redactor::default(),
            &[
                ("ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘǫʀꜱᴛᴜᴠᴡxʏᴢ", small),
                (
                    "ａｂｃｄｅｆｇｈｉｊｋｌｍｎｏｐｑｒｓｔｕｖｗｘｙｚ",
                    small,
                ),
                (
                    "ＡＢＣＤＥＦＧＨＩＪＫＬＭＮＯＰＱＲＳＴＵＶＷＸＹＺ",
                    capital,
                ),
                ("𝐚𝐛𝐜𝐝𝐞𝐟𝐠𝐡𝐢𝐣𝐤𝐥𝐦𝐧𝐨𝐩𝐪𝐫𝐬𝐭𝐮𝐯𝐰𝐱𝐲𝐳", small),
                ("𝐀𝐁𝐂𝐃𝐄𝐅𝐆𝐇𝐈𝐉𝐊𝐋𝐌𝐍𝐎𝐏𝐐𝐑𝐒𝐓𝐔𝐕𝐖𝐗𝐘𝐙", capital),
                // The script and double-struck alphabets have letters outside the block.
                ("𝒜ℬ𝒞𝒟ℰℱ𝒢ℋℐ𝒥𝒦ℒℳ𝒩𝒪𝒫𝒬ℛ𝒮𝒯𝒰𝒱𝒲𝒳𝒴𝒵", capital),
                ("𝒶𝒷𝒸𝒹ℯ𝒻ℊ𝒽𝒾𝒿𝓀𝓁𝓂𝓃ℴ𝓅𝓆𝓇𝓈𝓉𝓊𝓋𝓌𝓍𝓎𝓏", small),
                ("𝔸𝔹ℂ𝔻𝔼𝔽𝔾ℍ𝕀𝕁𝕂𝕃𝕄ℕ𝕆ℙℚℝ𝕊𝕋𝕌𝕍𝕎𝕏𝕐ℤ", capital),
                ("𝔄𝔅ℭ𝔇𝔈𝔉𝔊ℌℑ𝔍𝔎𝔏𝔐𝔑𝔒𝔓𝔔ℜ𝔖𝔗𝔘𝔙𝔚𝔛𝔜ℨ", capital),
                ("ⒶⒷⒸ ⓐⓑⓒ ⒜⒝⒞ 🄰🄱🄲 🅐🅑🅒 🅰🅱🅲 🇦🇧🇨", "ABC abc abc ABC ABC ABC ABC"),
                ("ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻ", "abcdefghijklmnoprstuvwxyz"),
            ],
        );
    }

    #[test]
    fn a_character_that_is_no_other_form_of_a_letter_shows_its_code_point() {
        check(
            &redactor(),
            &[
                ("жук", "[U+0436][U+0443][U+043A]"),
                ("⛃ ａ：５", "[U+26C3] a[U+FF1A][U+FF1x]"),
                // The last place alone would still tell a mathematical digit's half.
                ("𝟏𝟗 ⁴", "[U+1D7xx][U+1D7xx] 0"),
            ],
        );
    }

    #[test]
    fn an_identifier_is_taken_out_and_a_number_is_not_one() {
        assert_eq!(shape(json!("sb-3f9a27bc")), "s<id>");
        assert_eq!(shape(json!("1234567890")), "0000000000");
    }

    #[test]
    fn a_translated_text_is_english_and_an_unknown_key_is_marked() {
        assert_eq!(
            plain(&flatten(
                &json!({"translate": "chat.square_brackets", "with": ["a"]})
            )),
            "[a]"
        );
        assert_eq!(
            plain(&flatten(
                &json!({"translate": "hud.x", "fallback": "%2$s-%1$s", "with": ["a", 2]})
            )),
            "[unknown translate key]2-a"
        );
    }

    #[test]
    fn a_deep_or_long_component_is_cut() {
        let mut deep = json!("x");
        for _ in 0..100 {
            deep = json!({"text": "", "extra": [deep]});
        }
        assert_eq!(plain(&flatten(&deep)), "[cut]");
        assert!(flatten(&json!("x".repeat(100_000))).len() <= MAX_PIECES);
    }
}
