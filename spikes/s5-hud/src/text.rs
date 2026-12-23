//! Text components as JSON, flattened into the pieces a player would see, and their shapes
//! with everything private taken out.

use std::{
    collections::BTreeSet,
    fmt::Write as _,
    net::{IpAddr, Ipv4Addr},
    rc::Rc,
};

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
                match icon(text) {
                    Some(icon) => push_mark(icon.to_owned(), font, out),
                    None => push_text(text, font, out),
                }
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

/// The mark that `text` is, if it's what `repair` puts in an icon's place.
fn icon(text: &str) -> Option<&str> {
    let mark = text.strip_prefix('[')?.strip_suffix(']')?;
    let sprite = mark.strip_prefix("sprite ").is_some_and(|name| {
        name.contains(':')
            && name.chars().all(|c| {
                c.is_ascii_lowercase()
                    || c.is_ascii_digit()
                    || matches!(c, ':' | '/' | '.' | '-' | '_')
            })
    });
    (sprite || mark == "player head").then_some(mark)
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

/// What an address is likely to end in. Another word with a dot in it is a text ("Nr.Label"),
/// unless it ends in two letters, as a country's do, or holds the server's own name.
const DOMAINS: &str = "\
    academy agency app army art asia at be best biz blog blue bot br ca cafe cat cc center ch \
    chat city click cloud club co codes com community company cool cyou cz day de design dev \
    digital direct dk earth edu email energy es eu events expert express family fan fans farm \
    fi foundation fr fun fyi gallery game games gg gift gl global gmbh gold gov group guide \
    guru haus help host hosting house icu info ink int international io it kim land lgbt life \
    link live lol love ltd market mc me media mobi moe monster name net network news ninja nl \
    no observer one online org page party pink pl play plus press pro pw quest red rest rip \
    rocks ru run sale sbs school se sexy shop show site social software solutions space store \
    studio support surf systems team tech tk to today tools top town tv uk university us vip \
    watch website wiki win work works world wtf xyz zip zone";

/// What stands behind a number, or between two ("1d12h30m", "500x500"), and is no part of a code.
const UNITS: &str = "\
    am b d day days er h hour hours hp j k km m min mins mio mo mrd ms pm s sec secs sek std t tag \
    tage th uhr v w x xp y";

/// What stands before a level's or a rank's number, written as one word with it ("Lvl50").
const LEVELS: &str = "level lv lvl prestige rang rank stufe tier top";

/// Parts of an address that name no server. They stand in ordinary words ("Players"), so they
/// count as whole words only.
const ORDINARY: &str = "\
    craft game games host hub join lobby mine minecraft net network node play server test the \
    web www";

/// What was found and is taken out. Where two overlap, the first of these stands for both.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Token {
    Address,
    Me,
    Player,
    Server,
    Id,
    Word,
}

impl Token {
    fn text(self) -> &'static str {
        match self {
            Self::Address => "<address>",
            Self::Me => "<me>",
            Self::Player => "<player>",
            Self::Server => "<server>",
            Self::Id => "<id>",
            Self::Word => "<word>",
        }
    }
}

/// A player's name, as `searched` gives it.
#[derive(Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Name {
    whole: Vec<char>,
    /// Whether it's found inside a longer word too.
    inside: bool,
    /// What is searched for where the name is written apart: its letters and digits, with its
    /// lines only if it has fewer than four of those. Nothing for a name of up to three.
    apart: Vec<char>,
}

impl Name {
    fn new(whole: Vec<char>, inside: bool) -> Self {
        let mut apart = whole.clone();
        apart.retain(|c| c.is_alphanumeric());
        if apart.len() < 4 {
            apart.clone_from(&whole);
            apart.retain(|c| is_word(*c));
        }
        if whole.len() < 4 {
            apart.clear();
        }
        Self {
            whole,
            inside,
            apart,
        }
    }

    /// Every place of the name in `text`, whose letters are `letters`.
    fn find(&self, text: &[char], letters: &Letters, mut found: impl FnMut(usize, usize)) {
        find_word(text, &self.whole, self.inside, &mut found);
        let letters = if self.apart.contains(&'_') {
            &letters.lined
        } else {
            &letters.plain
        };
        if !self.apart.is_empty() {
            find_apart(text, letters, &self.apart, found);
        }
    }
}

/// A text's letters and digits, each with its place.
struct Letters {
    plain: Vec<(usize, char)>,
    /// With the lines (`_`) that a name can hold.
    lined: Vec<(usize, char)>,
}

impl Letters {
    fn new(text: &[char]) -> Self {
        let of = |of: fn(char) -> bool| {
            let chars = text.iter().copied().enumerate();
            chars.filter(|(_, c)| of(*c)).collect()
        };
        Self {
            plain: of(char::is_alphanumeric),
            lined: of(is_word),
        }
    }
}

/// What the summary must never show.
#[derive(Debug, Default)]
pub struct Redactor {
    /// The account's own name.
    me: Name,
    /// Every other name the tab list held, and the words of its display names.
    players: BTreeSet<Name>,
    /// The server's host, and the names in it, as `searched` gives them.
    host: Vec<char>,
    names: Vec<Vec<char>>,
}

impl Redactor {
    /// For the account `me` on `host`; `players` are the names the tab list held.
    pub fn new<'a>(me: &str, host: &str, players: impl Iterator<Item = &'a str>) -> Self {
        let me = folded(me);
        let players = players
            .map(|name| {
                let name = folded(&plain(&flatten_name(name)));
                // A Bedrock player's name carries a prefix, and some tab lists put spaces around it.
                let first = name.iter().position(|c| is_word(*c)).unwrap_or(name.len());
                let last = name.iter().rposition(|c| is_word(*c)).unwrap_or(first);
                name.get(first..=last).unwrap_or_default().to_vec()
            })
            .filter(|name| {
                (2..=16).contains(&name.len())
                    && name.iter().any(|c| c.is_alphabetic())
                    && *name != me
            })
            .map(|name| {
                let inside = name.len() > 3;
                Name::new(name, inside)
            })
            .collect();
        let host = folded(host.trim_end_matches('.'));
        let inside = me.len() > 2;
        Self {
            me: Name::new(me, inside),
            players,
            names: server_names(&host.iter().collect::<String>())
                .iter()
                .map(|name| name.chars().collect())
                .collect(),
            host,
        }
    }

    /// With each word of `shown`, the tab list's display names, as a player's name: some servers
    /// write the name there alone. A word of up to three characters isn't one, nor one that reads as
    /// an amount or a level: it would take the sidebar's amounts with it. An ordinary word counts by
    /// itself only.
    pub fn with_words_of(mut self, shown: impl Iterator<Item = Pieces>) -> Self {
        for pieces in shown {
            let (text, _) = searched_text(pieces.iter());
            for (from, to) in runs(&text, is_word) {
                let word = &text[from..to];
                let known = word == self.me.whole || self.names.iter().any(|name| name == word);
                if word.len() > 3
                    && word.iter().any(|c| c.is_alphabetic())
                    && !known
                    && !is_amount(word)
                {
                    self.players
                        .insert(Name::new(word.to_vec(), !is_ordinary(word)));
                }
            }
        }
        self
    }

    /// The shape of `pieces`, a display name of the tab list, without a letter: every word is a
    /// token.
    pub fn words_shape(&self, pieces: &[Piece]) -> String {
        let (text, from) = searched_text(pieces.iter());
        let words = runs(&text, is_word).into_iter();
        let words = words
            .map(|(first, end)| (first, end - 1, Token::Word))
            .collect();
        self.written(&[pieces], &from, words).concat()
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
        let (text, from) = searched_text(parts.iter().flat_map(|part| part.iter()));
        self.written(parts, &from, self.tokens(&text))
    }

    /// `parts` with `found` taken out, as ranges in the text as it's searched, of whose characters
    /// `from` says which piece each came from.
    fn written(
        &self,
        parts: &[&[Piece]],
        from: &[usize],
        found: Vec<(usize, usize, Token)>,
    ) -> Vec<String> {
        let mut tokens = vec![None; parts.iter().map(|part| part.len()).sum()];
        for (first, last, token) in found {
            tokens[from[first]..=from[last]].fill(Some(""));
            tokens[from[first]] = Some(token.text());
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
                    // Of a mark only a sprite's or a key's name is the server's.
                    (What::Mark(mark), None) => {
                        let _ = match mark.split_once(' ') {
                            Some((kind @ ("sprite" | "keybind"), name)) => {
                                write!(out, "[{kind} {}]", self.name_shape(name))
                            }
                            _ => write!(out, "[{mark}]"),
                        };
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
    /// the token in their place. What two searches find overlapping is taken out as one: a part
    /// that only one of them found would else stay.
    fn tokens(&self, text: &[char]) -> Vec<(usize, usize, Token)> {
        let mut found = self.finds(text);
        found.sort_unstable();
        let mut tokens: Vec<(usize, usize, Token)> = Vec::new();
        for (from, to, token) in found {
            match tokens.last_mut() {
                Some((_, last, first)) if from <= *last => {
                    *last = (*last).max(to - 1);
                    *first = token.min(*first);
                }
                _ => tokens.push((from, to - 1, token)),
            }
        }
        tokens
    }

    /// Every address in `text`, as a range, with what hangs on it.
    fn addresses(&self, text: &[char]) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        let parts = runs(text, is_host);
        for (start, end) in parts
            .into_iter()
            .flat_map(|(from, to)| between_dots(text, from, to))
        {
            let (from, to) = trimmed(text, start, end);
            let word = &text[from..to];
            // An invite is often written without its site's name: ".gg/code".
            let short = (from > start || word == ['g', 'g'])
                && is_ending(&word.iter().collect::<String>())
                && path_end(text, to) > to + 1;
            if short || self.is_address(word) {
                found.push((mail_start(text, from), path_end(text, to)));
            }
        }
        let numbers = runs(text, |c| c.is_ascii_digit() || c == '.');
        for (start, end) in numbers
            .into_iter()
            .flat_map(|(from, to)| between_dots(text, from, to))
        {
            let (from, to) = trimmed(text, start, end);
            if is_ipv4(text, from, to) {
                found.push((mail_start(text, from), path_end(text, to)));
            }
        }
        for (from, to) in runs(text, |c| c.is_ascii_hexdigit() || c == ':') {
            if let Some((from, to)) = ipv6(text, from, to) {
                found.push((from, path_end(text, to)));
            }
        }
        find_all(text, &self.host, |from, to| {
            found.push((from, path_end(text, to)));
        });
        found
    }

    /// Every find in `text`, as a range.
    fn finds(&self, text: &[char]) -> Vec<(usize, usize, Token)> {
        let mut found = Vec::new();
        for (from, to) in self.addresses(text) {
            found.push((from, to, Token::Address));
        }
        let (joined, places) = joined(text);
        if joined.len() < text.len() {
            for (from, to) in self.addresses(&joined) {
                found.push((places[from], places[to - 1] + 1, Token::Address));
            }
        }
        for (from, to) in runs(text, |c| c.is_ascii_hexdigit() || c == '-') {
            let word = &text[from..to];
            let hex = word.iter().filter(|c| **c != '-').count();
            let digits = word.iter().filter(|c| c.is_ascii_digit()).count();
            if hex >= 8 && digits >= 1 && digits < hex {
                found.push((from, to, Token::Id));
            }
        }
        let letters = Letters::new(text);
        self.me.find(text, &letters, |from, to| {
            found.push((from, to, Token::Me));
        });
        for name in &self.players {
            name.find(text, &letters, |from, to| {
                found.push((from, to, Token::Player));
            });
        }
        for name in &self.names {
            find_word(text, name, !is_ordinary(name), |from, to| {
                found.push((from, to, Token::Server));
            });
            find_apart(text, &letters.plain, name, |from, to| {
                found.push((from, to, Token::Server));
            });
        }
        // The digits beside a name or an address may be a value's.
        let mut ids = codes(text);
        ids.retain(|(from, to)| {
            found
                .iter()
                .all(|(first, end, _)| end <= from || to <= first)
        });
        found.extend(ids.into_iter().map(|(from, to)| (from, to, Token::Id)));
        found
    }

    /// Whether `word`, letters, digits, dots, dashes and lines, holds an address's ending or the
    /// server's name. What hangs on an ending can be a dash, a digit or one more dot.
    fn is_address(&self, word: &[char]) -> bool {
        let text: String = word.iter().collect();
        let labels: Vec<&str> = text.split('.').collect();
        let [.., before, last] = labels.as_slice() else {
            return false;
        };
        let letters = |label: &str| label.chars().filter(|c| c.is_alphabetic()).count();
        let first_word = |label: &str| -> String {
            let word = label.chars().take_while(|c| c.is_alphabetic());
            word.collect()
        };
        let ending = first_word(last);
        is_ending(&ending)
            || last.starts_with("xn--")
            || (ending.chars().count() == 2 && letters(before) >= 2)
            || labels
                .windows(2)
                .any(|pair| letters(pair[0]) >= 2 && is_ending(&first_word(pair[1])))
            || (last.chars().all(char::is_alphabetic)
                && self
                    .names
                    .iter()
                    .filter(|name| !is_ordinary(name))
                    .any(|name| word.windows(name.len()).any(|part| part == name)))
    }
}

/// What the server can be called by its `host`: every part of it but the ending, whole and at its
/// dashes, also without digits at its ends and without an "mc" there. None for an IP address, and
/// none of one or two characters: those stand in every text.
fn server_names(host: &str) -> BTreeSet<String> {
    let labels: Vec<&str> = host.split('.').collect();
    let ending = match labels.as_slice() {
        _ if host.parse::<IpAddr>().is_ok() => labels.len(),
        [_] => 0,
        [
            _,
            ..,
            "ac" | "co" | "com" | "edu" | "gov" | "net" | "org",
            last,
        ] if last.len() == 2 => 2,
        _ => 1,
    };
    let no_digits = |name: &str| name.trim_matches(|c: char| c.is_ascii_digit()).to_owned();
    let mut names = BTreeSet::new();
    for label in &labels[..labels.len() - ending] {
        let joined = label.replace('-', "");
        for name in label.split('-').chain([*label, joined.as_str()]) {
            let letters = no_digits(name);
            let short = letters
                .strip_prefix("mc")
                .or_else(|| letters.strip_suffix("mc"))
                .map(no_digits);
            names.extend([name.to_owned(), letters].into_iter().chain(short));
        }
    }
    names.retain(|name| name.chars().count() >= 3 && name.chars().any(char::is_alphabetic));
    names
}

fn is_ending(label: &str) -> bool {
    DOMAINS.split(' ').any(|ending| ending == label)
}

fn is_ordinary(name: &[char]) -> bool {
    ORDINARY
        .split(' ')
        .any(|word| word.chars().eq(name.iter().copied()))
}

/// Whether `word` reads as an amount or a level: a number with one unit of any length
/// ("1250Coins", so a name like "7Steve" too), several with known ones ("12h30m"), "Lvl50".
fn is_amount(word: &[char]) -> bool {
    let digits = word.iter().take_while(|c| c.is_ascii_digit()).count();
    (digits > 0 && word[digits..].iter().all(|c| c.is_alphabetic()))
        || has_known_units(word)
        || is_level(word)
}

/// The IDs in `text` beside the hexadecimal ones, as ranges: a word of eight characters or more
/// that changes between letters and digits more than once, or groups of one length between dashes,
/// with both in one of them. A number with its unit or a label with its number is none.
fn codes(text: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (start, end) in runs(text, |c| c.is_alphanumeric() || c == '-') {
        let run = &text[start..end];
        let groups = runs(run, char::is_alphanumeric);
        let len = |(from, to): &(usize, usize)| to - from;
        let has_both = |(from, to): &(usize, usize)| {
            let word = &run[*from..*to];
            word.iter().any(char::is_ascii_digit)
                && word.iter().any(|c| c.is_alphabetic())
                && !has_known_units(word)
                && !is_level(word)
        };
        if let [(from, _), .., (_, to)] = groups.as_slice()
            && groups.iter().map(len).sum::<usize>() >= 8
            && groups.windows(2).all(|pair| len(&pair[0]) == len(&pair[1]))
            && groups.iter().any(has_both)
        {
            found.push((start + from, start + to));
            continue;
        }
        for (from, to) in groups {
            let word = &run[from..to];
            let pairs = word.windows(2);
            let changes = pairs.filter(|pair| pair[0].is_ascii_digit() != pair[1].is_ascii_digit());
            // A label of three letters or more before a size is no part of it ("SkyWars4x2").
            let label = word.iter().take_while(|c| c.is_alphabetic()).count();
            let value = if label < 3 { word } else { &word[label..] };
            if word.len() >= 8 && changes.count() > 1 && !has_known_units(value) {
                found.push((start + from, start + to));
            }
        }
    }
    found
}

/// Whether `word` is one of `LEVELS` with its number.
fn is_level(word: &[char]) -> bool {
    let letters = word.iter().take_while(|c| !c.is_ascii_digit()).count();
    let (label, number) = word.split_at(letters);
    let mut levels = LEVELS.split(' ');
    levels.any(|level| level.chars().eq(label.iter().copied()))
        && !number.is_empty()
        && number.iter().all(char::is_ascii_digit)
}

/// Whether `word` is made of numbers, each with one of `UNITS` or none behind it.
fn has_known_units(word: &[char]) -> bool {
    word.first().is_some_and(char::is_ascii_digit)
        && word
            .split(char::is_ascii_digit)
            .filter(|unit| !unit.is_empty())
            .all(|unit| {
                let mut units = UNITS.split(' ');
                units.any(|known| known.chars().eq(unit.iter().copied()))
            })
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_host(c: char) -> bool {
    is_word(c) || matches!(c, '.' | '-')
}

/// The text of `pieces` as names and addresses are searched in it, and of each of its characters
/// the piece it came from.
fn searched_text<'a>(pieces: impl Iterator<Item = &'a Piece>) -> (Vec<char>, Vec<usize>) {
    let chars = pieces.enumerate().filter_map(|(at, piece)| {
        let c = match &piece.what {
            What::Char(c) => searched(*c)?,
            // A mark separates words.
            What::Mark(_) => '\0',
        };
        Some((c, at))
    });
    chars.unzip()
}

/// `text` as names and addresses are searched in it.
fn folded(text: &str) -> Vec<char> {
    text.chars().filter_map(searched).collect()
}

/// `text` as an address is searched past a foreign character in it: without each single one that
/// isn't ASCII and has parts of an address on both sides, and of each character left its place.
fn joined(text: &[char]) -> (Vec<char>, Vec<usize>) {
    let kept = text.iter().copied().enumerate().filter(|(at, c)| {
        let (before, after) = (&text[..*at], &text[at + 1..]);
        let is_part = |c: Option<&char>| c.is_some_and(|c| is_host(*c) || *c == '/');
        if c.is_ascii() || c.is_alphanumeric() || !is_part(before.last()) || !is_part(after.first())
        {
            return true;
        }
        let of_host = |c: &&char| is_host(**c);
        let before = &before[before.len() - before.iter().rev().take_while(of_host).count()..];
        let after = &after[..after.iter().take_while(of_host).count()];
        // A value is parted from an address by it ("5M│www"), unless every letter is ("p·1·a·y").
        let is_value = |word: &[char]| word.split(|c| *c == '.').all(has_known_units);
        (is_value(before) && after.len() > 1) || (is_value(after) && before.len() > 1)
    });
    kept.map(|(at, c)| (c, at)).unzip()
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

/// The parts of the range between its runs of dots: those separate as a space does.
fn between_dots(text: &[char], from: usize, to: usize) -> Vec<(usize, usize)> {
    let mut parts = Vec::new();
    let mut start = from;
    for at in from..to {
        if text[at..to].starts_with(&['.', '.']) {
            parts.push((start, at));
            start = at + 1;
        }
    }
    parts.push((start, to));
    parts
}

/// Whether the range, a run of digits and dots, is an IPv4 address. One that hangs on a letter
/// ("v1.2.3.4") or reads as a number in the billions ("1.234.200.100") is one only if a port or a
/// path hangs on it: else its digits, which are hidden anyway, are all it tells.
fn is_ipv4(text: &[char], from: usize, to: usize) -> bool {
    let word: String = text[from..to].iter().collect();
    let thousands = word.split('.').skip(1).all(|group| group.len() == 3);
    word.parse::<Ipv4Addr>().is_ok()
        && (path_end(text, to) > to || !(thousands || is_glued(text, from, to)))
}

/// The IPv6 address in the range, a run of hexadecimal digits and colons. A time or a score is
/// none: an address has a group of three digits or more, and eight groups, a gap or a letter.
fn ipv6(text: &[char], mut from: usize, mut to: usize) -> Option<(usize, usize)> {
    // The end of a word before it ("Adresse:") and the beginning of one behind it are no group.
    if from > 0 && text[from - 1].is_alphabetic() {
        from += text[from..to].iter().position(|c| *c == ':')?;
    }
    if text.get(to).is_some_and(|c| c.is_alphabetic()) {
        to = from + text[from..to].iter().rposition(|c| *c == ':')? + 1;
    }
    if text[from..to].starts_with(&[':']) && !text[from..to].starts_with(&[':', ':']) {
        from += 1;
    }
    if text[from..to].ends_with(&[':']) && !text[from..to].ends_with(&[':', ':']) {
        to -= 1;
    }
    let word = &text[from..to];
    let groups: Vec<&[char]> = word
        .split(|c| *c == ':')
        .filter(|group| !group.is_empty())
        .collect();
    let gap = word.windows(2).any(|pair| pair == [':', ':']);
    let letter = word.iter().any(|c| c.is_alphabetic());
    let long = groups.iter().any(|group| group.len() > 2);
    let is_one = groups.iter().all(|group| group.len() <= 4)
        && (groups.len() >= 8
            || (long && gap && groups.len() >= 2)
            || (long && letter && groups.len() >= 4));
    is_one.then_some((from, to))
}

/// The range without dots, dashes and lines at its ends: a sentence's full stop is no address's.
fn trimmed(text: &[char], mut from: usize, mut to: usize) -> (usize, usize) {
    while from < to && matches!(text[from], '.' | '-' | '_') {
        from += 1;
    }
    while from < to && matches!(text[to - 1], '.' | '-' | '_') {
        to -= 1;
    }
    (from, to)
}

/// Where an address that ends at `to` ends with what hangs on it: a port, then a path or a query
/// up to the next space.
fn path_end(text: &[char], to: usize) -> usize {
    let run = |from: usize, of: fn(&char) -> bool| {
        from + text[from..].iter().take_while(|c| of(c)).count()
    };
    let mut end = to;
    if text.get(to) == Some(&':') {
        let port = run(to + 1, char::is_ascii_digit);
        if port > to + 1 {
            end = port;
        }
    }
    if matches!(text.get(end), Some('/' | '?' | '#')) {
        end = run(end, char::is_ascii_graphic);
    }
    end
}

/// Where an address that begins at `from` begins with the mailbox before it, if one is.
fn mail_start(text: &[char], from: usize) -> usize {
    match text[..from].split_last() {
        Some(('@', before)) => {
            let mailbox = before.iter().rev().take_while(|c| c.is_ascii_graphic());
            from - 1 - mailbox.count()
        }
        _ => from,
    }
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

/// Whether a letter stands right before `from` or right after `to`.
fn is_glued(text: &[char], from: usize, to: usize) -> bool {
    let letter = |c: Option<&char>| c.is_some_and(|c| c.is_alphabetic());
    letter(text[..from].last()) || letter(text.get(to))
}

/// Every place of `name`, with the letters it hangs on: what's left of an ordinary word would tell
/// a short name. Without `inside`, only where it hangs on none.
fn find_word(text: &[char], name: &[char], inside: bool, mut found: impl FnMut(usize, usize)) {
    find_all(text, name, |from, to| {
        if !inside && is_glued(text, from, to) {
            return;
        }
        let letters = |c: &&char| c.is_alphabetic();
        let before = text[..from].iter().rev().take_while(letters).count();
        let after = text[to..].iter().take_while(letters).count();
        found(from - before, to + after);
    });
}

/// Every place where `name` is written with something between its letters ("My Server"), whole
/// words only. `letters` are those of `text`.
fn find_apart(
    text: &[char],
    letters: &[(usize, char)],
    name: &[char],
    mut found: impl FnMut(usize, usize),
) {
    for part in letters.windows(name.len()) {
        if let [(from, _), .., (last, _)] = part
            && last - from >= name.len()
            && part.iter().map(|(_, c)| c).eq(name)
            && !is_glued(text, *from, last + 1)
        {
            found(*from, last + 1);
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
        // A digit of another script or form: any part of its code point could tell which it is.
        _ if c.is_numeric() => out.push_str("[U+digit]"),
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
    fn wrong(redactor: &Redactor, cases: &[(&str, &str)]) -> Vec<String> {
        cases
            .iter()
            .map(|(text, shape)| (text, shape, redactor.shape(&flatten(&json!(text)))))
            .filter(|(_, shape, shown)| **shape != shown)
            .map(|(text, shape, shown)| format!("{text}: {shown}, not {shape}"))
            .collect()
    }

    fn check(redactor: &Redactor, cases: &[(&str, &str)]) {
        let wrong = wrong(redactor, cases);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Texts and their shapes, by the `--server` they're shown on.
    type OnServers<'a> = [(&'a str, &'a [(&'a str, &'a str)])];

    fn check_on(servers: &OnServers<'_>) {
        let wrong: Vec<String> = servers
            .iter()
            .flat_map(|(host, cases)| {
                let redactor = Redactor::new("AfkBot1", host, [].into_iter());
                wrong(&redactor, cases)
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn digits_become_zeros_and_the_rest_of_a_value_stays() {
        assert_eq!(shape(json!("Label 123,45M")), "Label 000,00M");
        assert_eq!(shape(json!("x² ½ ①")), "x0 0 [U+digit]");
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
        assert_eq!(shape(json!("1AfkBot12")), "0<me>0");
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

    /// With the letters it hangs on, as the server's name: "Ba", a token and "ce" would tell a
    /// player's name too.
    #[test]
    fn a_name_inside_a_longer_word_is_taken_out() {
        let players = ["Other_Player", "Abcdef123_xy", "Lanc", "Kit", "Xy"];
        check(
            &Redactor::new("AfkBot1", "mc.example.com", players.into_iter()),
            &[
                ("VIPOther_Player", "<player>"),
                ("[1]Other_Player12 7", "[0]<player>00 0"),
                ("Balance: 5", "<player>: 0"),
                ("xAfkBot1x", "<me>"),
                // A name of two or three characters is in too many words: only by itself.
                (
                    "Kit Kitchen Kit7 _Kit_",
                    "<player> Kitchen <player>0 _<player>_",
                ),
                ("Xy Galaxy", "<player> Galaxy"),
            ],
        );
    }

    #[test]
    fn a_name_that_begins_like_an_id_is_a_name() {
        let players = ["Abcdef123_xy", "00000000a_z"];
        check(
            &Redactor::new("Deadbeef1_Bot", "mc.example.com", players.into_iter()),
            &[
                ("Abcdef123_xy", "<player>"),
                ("» 00000000A_Z «", "» <player> «"),
                ("Deadbeef1_Bot-3f9a27bc", "<me><id>"),
                ("3f9a27bc", "<id>"),
            ],
        );
    }

    #[test]
    fn a_name_with_other_characters_in_it_is_found() {
        let players = [
            "Foo-Bar",
            ".Bed Rock7",
            "§aGreen§r_One",
            "Иван_7",
            "»»",
            "17:05",
        ];
        check(
            &Redactor::new("AfkBot1", "mc.example.com", players.into_iter()),
            &[
                ("Foo-Bar: 5", "<player>: 0"),
                (".Bed Rock7", ".<player>"),
                ("green_one", "<player>"),
                ("Иван_7", "<player>"),
                ("»» 17:05", "»» 00:00"),
            ],
        );
    }

    /// A HUD drawn with a resource pack puts spacing glyphs between letters.
    #[test]
    fn a_name_with_something_between_its_letters_is_found() {
        let players = ["Other_Player", "Kite", "Kit", "A_b1", "Foo-Bar"];
        check(
            &Redactor::new("AfkBot1", "mc.example.com", players.into_iter()),
            &[
                (
                    "A\u{f801}f\u{f801}k\u{f801}B\u{f801}o\u{f801}t\u{f801}1: 5",
                    "<me>: 0",
                ),
                ("Hi A f k B o t 1!", "Hi <me>!"),
                ("» ᴀ·ꜰ·ᴋ·ʙ·ᴏ·ᴛ·1 «", "» <me> «"),
                ("Afk Bot1", "<me>"),
                ("O t h e r _ P l a y e r", "<player>"),
                ("[VIP] Other Player 12", "[VIP] <player> 00"),
                (
                    "V\u{f801}I\u{f801}P\u{f801}K\u{f801}i\u{f801}t\u{f801}e",
                    "V[U+F801]I[U+F801]P[U+F801]<player>",
                ),
                ("A _ b 1", "<player>"),
                ("F o o B a r", "<player>"),
                // Only whole words are put together, and three letters stand in many texts.
                ("K i t, Lucki te, a b 1", "K i t, Lucki te, a b 0"),
            ],
        );
    }

    /// The words of a mark are this tool's own, whoever is called so.
    #[test]
    fn an_icon_is_no_text() {
        let players = ["Player", "Head", "Sprite", "Stone", "Unknown"];
        let redactor = Redactor::new("AfkBot1", "mc.example.com", players.into_iter());
        let shape = |component: Value| redactor.shape(&flatten(&component));
        // As `repair` writes an icon, and as azalea does.
        assert_eq!(
            shape(json!([{"text": "[player head]"}, " Head 3"])),
            "[player head] <player> 0"
        );
        assert_eq!(
            shape(json!([{"text": "[sprite minecraft:item/stone]"}, {"sprite": "x:y/afkbot1"}])),
            "[sprite minecraft:item/<player>][sprite x:y/<me>]"
        );
        assert_eq!(
            shape(json!({"translate": "x.y"})),
            "[unknown translate key]x.y"
        );
        assert_eq!(shape(json!("[sprite Head]")), "[<player> <player>]");
    }

    #[test]
    fn a_name_split_between_two_parts_is_found() {
        let (prefix, name) = (flatten(&json!("» Afk")), flatten_name("§aBot1§r x"));
        assert_eq!(redactor().shapes(&[&prefix, &name]), ["» <me>", " x"]);
    }

    #[test]
    fn the_servers_address_and_name_are_taken_out() {
        assert_eq!(shape(json!("play.example.com")), "<address>");
        assert_eq!(shape(json!("Shop: www.example.net.")), "Shop: <address>.");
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
                ("ѕʜᴏᴘ.ᴇхᴀᴍᴘʟᴇ.ɴᴇᴛ", "<address>"),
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
                ("⛃ ａ：５", "[U+26C3] a[U+FF1A][U+digit]"),
            ],
        );
    }

    /// Few of the sets of ten begin at a round place, and `⓪` is a set of its own: any part of its
    /// code point would tell of the digit.
    #[test]
    fn nothing_tells_a_digit_in_a_rare_form_from_another() {
        let wrong: Vec<String> = "⓪①⑨➀➉➊➏➐➓⓵❶⑴⒈０９٣𝟏𝟗𝟘Ⅳ"
            .chars()
            .map(|digit| format!("{digit}: {}", shape(json!(digit.to_string()))))
            .filter(|shown| !shown.ends_with(": [U+digit]"))
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert_eq!(shape(json!("⁰⁴²½")), "0000");
    }

    /// The code behind an invite's address leads to the server as the address itself does.
    #[test]
    fn what_follows_an_address_goes_with_it() {
        check(
            &redactor(),
            &[
                (
                    "Discord: example-placeholder.gg/Example-Code",
                    "Discord: <address>",
                ),
                ("example.com/invite/Example-Code now", "<address> now"),
                (
                    "https://www.example.net/vote?id=Ab-12#top, x",
                    "https://<address> x",
                ),
                ("example.net?ref=AbC", "<address>"),
                ("play.example.com:25565/AbC", "<address>"),
                (
                    "ᴇxᴀᴍᴘʟᴇ-ᴘʟᴀᴄᴇʜᴏʟᴅᴇʀ．ɢɢ／ＥｘａｍｐｌｅＣｏｄｅ",
                    "<address>",
                ),
                (".gg/Example-Code", ".<address>"),
                ("» gg/Example-Code", "» <address>"),
                ("Mail: some.one@example.net", "Mail: <address>"),
                ("my_shop.example.net", "<address>"),
                // What doesn't hang on an address stays.
                ("play.example.com: 5", "<address>: 0"),
                ("(play.example.com) /spawn", "(<address>) /spawn"),
                ("K/D 5/3 de/en Coins/h", "K/D 0/0 de/en Coins/h"),
            ],
        );
    }

    /// Dots lead to an address as a space does, and a bullet is searched as a dot.
    #[test]
    fn a_run_of_dots_hides_no_address() {
        check_on(&[(
            "192.0.2.10",
            &[
                ("Vote...www.example.net", "Vote...<address>"),
                ("Vote.....www.example.net...", "Vote.....<address>..."),
                (
                    "Discord..example-placeholder.gg/Example-Code",
                    "Discord..<address>",
                ),
                (
                    "Discord··example-placeholder.gg/Example-Code",
                    "Discord··<address>",
                ),
                (
                    "Discord••example-placeholder.gg/Example-Code",
                    "Discord[U+2022][U+2022]<address>",
                ),
                ("Discord...gg/Example-Code", "Discord...<address>"),
                ("Vote•www.example.net", "<address>"),
                // What dots lead to besides stays.
                (
                    "Coins.....1.5M Nr..Label Loading...",
                    "Coins.....0.0M Nr..Label Loading...",
                ),
            ],
        )]);
    }

    /// A long line is split around its score's owner, one visible character, and a pack puts a
    /// spacing glyph between letters. A value that such a character parts from an address stays.
    #[test]
    fn an_address_with_a_foreign_character_in_it_is_found() {
        check_on(&[(
            "192.0.2.10",
            &[
                ("example-placeholder.g🎂g/Example now", "<address> now"),
                ("example-placeholder.gg/Exam🎂ple", "<address>"),
                ("example-placeholder.gg🎂/Example", "<address>"),
                ("shop.placeholder-x.n🎂et", "<address>"),
                ("Vote: www.placehol🎂der.net", "Vote: <address>"),
                (
                    "w\u{f801}w\u{f801}w\u{f801}.\u{f801}p\u{f801}1\u{f801}a\u{f801}y\u{f801}.\u{f801}n\u{f801}e\u{f801}t",
                    "<address>",
                ),
                ("192.0.2.10🎂/Token", "<address>"),
                (
                    "12.5M│www.example.net│1.250│5k",
                    "00.0M[U+2502]<address>[U+2502]0.000[U+2502]0k",
                ),
                ("7€www.example.net", "0[U+20AC]<address>"),
                // Nothing here is an address.
                (
                    "Nr.Lab🎂el 1.5🎂00M K.D│1.5 ★VIP★",
                    "Nr.Lab[U+1F382]el 0.0[U+1F382]00M K.D[U+2502]0.0 [U+2605]VIP[U+2605]",
                ),
                // Two of them part an address from what else stands there.
                ("Label│ │www.example.net", "Label[U+2502] [U+2502]<address>"),
                ("Label││www.example.net", "Label[U+2502][U+2502]<address>"),
            ],
        )]);
    }

    #[test]
    fn what_hangs_on_an_addresss_ending_goes_with_it() {
        check_on(&[(
            "192.0.2.10",
            &[
                ("www.example.net-7", "<address>"),
                ("www.example.net7: 5", "<address>: 0"),
                ("www.example.net_7b", "<address>"),
                ("www.example.net-7.5M", "<address>"),
                ("example-placeholder.nu-7", "<address>"),
                // Without the space after the full stop.
                ("On www.example.net.Vote now", "On <address> now"),
                (
                    "Nr.Label-7 2.Mo-3 1.5-2.5 Nr.7.Label",
                    "Nr.Label-0 0.Mo-0 0.0-0.0 Nr.0.Label",
                ),
            ],
        )]);
    }

    /// Without this its digits go and its letters stay. A kick can hold the user's own.
    #[test]
    fn an_ipv6_address_is_an_address() {
        check_on(&[(
            "mc.example.com",
            &[
                ("IP 2001:db8:85a3::8a2e, bye", "IP <address>, bye"),
                ("(2001:DB8:0:1:2:3:4:5)", "(<address>)"),
                ("Adresse:2001:db8:0:1:2:3:4:5.", "Adresse:<address>."),
                ("[2001:db8::1]:25565", "[<address>]:00000"),
                ("fe80::1 2001:db8::/32", "<address> <address>"),
                ("IP: 2001:db8:85a3:8d3:***", "IP: <address>:***"),
                // A time, a score, colons as an ornament.
                (
                    "12:34:56 1d:02:33 K:D:5 :: Score::1500 Balance::250",
                    "00:00:00 0d:00:00 K:D:0 :: Score::0000 Balance::000",
                ),
            ],
        )]);
    }

    /// Without this its digits go and its path stays. A number with dots is none, nor one of four
    /// groups that reads as thousands do: with nothing behind it, only its digits could tell.
    #[test]
    fn an_ipv4_address_is_an_address() {
        check_on(&[(
            "mc.example.com",
            &[
                (
                    "http://192.0.2.10/abc/Path?x=Token now",
                    "http://<address> now",
                ),
                ("IP: 192.0.2.10.", "IP: <address>."),
                ("Join 203.0.113.100:25565", "Join <address>"),
                ("198.51.100.100/Token", "<address>"),
                ("ip192.0.2.10/Token", "ip<address>"),
                ("１９２．０．２．１０", "<address>"),
                ("some.one@192.0.2.10", "<address>"),
                (
                    "1.250.000 12.5 1.5M 10.12.2026",
                    "0.000.000 00.0 0.0M 00.00.0000",
                ),
                (
                    "1.250.000.000$ 1.234.200.100",
                    "0.000.000.000$ 0.000.000.000",
                ),
                (
                    "v1.2.3.4 300.1.2.3 1.2.3.4.5",
                    "v0.0.0.0 000.0.0.0 0.0.0.0.0",
                ),
            ],
        )]);
    }

    #[test]
    fn an_invite_split_between_parts_is_one_address() {
        let parts =
            ["» example-placeholder.g", "g/Exam", "ple-Code «"].map(|part| flatten(&json!(part)));
        assert_eq!(
            redactor().shapes(&[&parts[0], &parts[1], &parts[2]]),
            ["» <address>", "", " «"]
        );
    }

    #[test]
    fn every_part_of_the_servers_address_but_its_ending_is_its_name() {
        check_on(&[
            (
                "mc.abc.example",
                &[
                    ("ABC Survival", "<server> Survival"),
                    ("» abc «", "» <server> «"),
                    ("ᴀʙᴄ", "<server>"),
                    ("Net worth, mc", "Net worth, mc"),
                ],
            ),
            (
                "myserver.hoster.example",
                &[
                    ("MyServer", "<server>"),
                    ("MYSERVER by Hoster", "<server> by <server>"),
                    ("Money: 5M", "Money: 0M"),
                ],
            ),
            (
                "play.example-placeholder.co.uk",
                &[
                    (
                        "ExamplePlaceholder Example-Placeholder",
                        "<server> <server>",
                    ),
                    ("Placeholder Network", "<server> Network"),
                    ("Coins", "Coins"),
                ],
            ),
            ("eu1.placeholder7mc.example", &[("Placeholder", "<server>")]),
        ]);
    }

    /// What's left of an ordinary word would tell a short name: "Is", a token, and nothing.
    #[test]
    fn the_servers_name_goes_with_the_letters_it_hangs_on() {
        check_on(&[
            (
                "mc.abc.example",
                &[
                    ("ABCNetwork", "<server>"),
                    ("Dabcd: 5", "<server>: 0"),
                    ("the_abc_7", "the_<server>_0"),
                    ("shop.abc.invalid", "<address>"),
                ],
            ),
            // Words that name no server, and stand in many texts.
            (
                "play.minecraft.example.com",
                &[
                    ("Players: 5", "Players: 0"),
                    ("Minecrafter", "Minecrafter"),
                    ("Play on Minecraft", "<server> on <server>"),
                ],
            ),
        ]);
    }

    #[test]
    fn the_servers_name_is_found_written_apart() {
        check_on(&[(
            "play.myserver.example",
            &[
                ("My Server 5", "<server> 0"),
                ("» M Y  S E R V E R «", "» <server> «"),
                ("My-Ser.ver", "<server>"),
                // Only whole words are put together.
                ("Dummy server", "Dummy server"),
            ],
        )]);
    }

    #[test]
    fn a_servers_ip_address_is_taken_out_and_other_numbers_stay() {
        check_on(&[
            (
                "192.0.2.10",
                &[
                    ("Join 192.0.2.10:25565", "Join <address>"),
                    ("1.234.567 0.5", "0.000.000 0.0"),
                ],
            ),
            ("2001:db8::1", &[("2001:db8::1", "<address>")]),
        ]);
    }

    #[test]
    fn an_address_is_known_by_its_ending() {
        let endings = "ca br vip cloud nu ir com.tr life website rocks today gmbh xn--p1ai net1";
        let texts: Vec<String> = endings
            .split(' ')
            .map(|ending| format!("Vote: example-placeholder.{ending}"))
            .collect();
        let cases: Vec<(&str, &str)> = texts
            .iter()
            .map(|text| (text.as_str(), "Vote: <address>"))
            .collect();
        check_on(&[
            ("192.0.2.10", &cases),
            (
                "192.0.2.10",
                &[("Nr.Label z.B. 1.5k 2.Mo", "Nr.Label z.B. 0.0k 0.Mo")],
            ),
        ]);
    }

    #[test]
    fn an_identifier_is_taken_out_and_a_number_is_not_one() {
        assert_eq!(shape(json!("sb-3f9a27bc")), "s<id>");
        assert_eq!(shape(json!("1234567890")), "0000000000");
    }

    /// A ban's number or a linking code. What reads as a value stays: a number with its unit, a
    /// label with its number, a time, a size.
    #[test]
    fn a_code_of_letters_and_digits_is_an_id() {
        let players = ["Other_Player", "Abcdef123_xy"];
        check(
            &Redactor::new("AfkBot1", "mc.example.com", players.into_iter()),
            &[
                ("Ban ID: #X7GK29QM", "Ban ID: #<id>"),
                ("Your code: XKCD-93FQ.", "Your code: <id>."),
                ("X7GK2-9QMBC-D8F3G", "<id>"),
                ("ʙᴀɴ x7ɢᴋ29ǫᴍ", "ban <id>"),
                ("sb_X7GK29QM", "sb_<id>"),
                ("Lobby-X7GK29QM", "Lobby-<id>"),
                (
                    "000,00M 1.250.000Coins 12500000Mio",
                    "000,00M 0.000.000Coins 00000000Mio",
                ),
                ("1250Coins Level100 Lvl50", "0000Coins Level000 Lvl00"),
                (
                    "1d12h30m15s 12h30min15s 1000x1000 500000m²",
                    "0d00h00m00s 00h00min00s 0000x0000 000000m0",
                ),
                (
                    "500K-1000K 5Mio-9Mio 11am-10pm",
                    "000K-0000K 0Mio-0Mio 00am-00pm",
                ),
                (
                    "Rank-100K Rang-Lvl5 Lobby-1234 Skyblock-S12",
                    "Rank-000K Rang-Lvl0 Lobby-0000 Skyblock-S00",
                ),
                ("SkyWars4x2 BedWars4v4", "SkyWars0x0 BedWars0v0"),
                ("23-Nov-2026 2026-12-23", "00-Nov-0000 0000-00-00"),
                // A name says more, and what stands beside it may be a value.
                ("12AfkBot12 Abcdef123_xy", "00<me>0 <player>"),
            ],
        );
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
