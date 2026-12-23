//! Why azalea couldn't read a packet, in the tool's own words. azalea says it nowhere but in an
//! error's text, and that quotes what the server sent. So nothing of the text is kept: what
//! leaves here is the packet's name, one of the kinds and one of the names below. All of them
//! are constants, of azalea's code or of this file.

/// Of a packet azalea couldn't read.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Fault {
    pub packet: String,
    pub kind: &'static str,
    /// The field or the type at fault, as azalea's code names it, if the error names one.
    pub field: Option<&'static str>,
}

/// How often a fault was seen, and how often the tool could repair the packet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Times {
    pub seen: u64,
    pub repaired: u64,
}

/// The one [`Fault`] that is of no packet: the session server's refusal, which azalea only logs.
pub const NO_SESSION: &str = "(session server)";
/// A packet whose name azalea doesn't say.
pub const UNNAMED: &str = "(another fault)";

const RANGE: &str = "a number out of its range";
const TYPE: &str = "a value of another type";
const TAG: &str = "an NBT tag it doesn't know";
const VARIANT: &str = "an unknown variant";
const KEY: &str = "an unknown key";
const MISSING: &str = "a missing key";
const PART: &str = "a part of a text it couldn't read";
const LENGTH: &str = "a length over its limit";
const DEEP: &str = "nested too deep";
const UTF8: &str = "a string that isn't UTF-8";
const SHORT: &str = "the data ended early";
const LEFT: &str = "bytes left over";
const PACKET: &str = "an unknown packet";
const FRAME: &str = "a packet it couldn't unpack";
const OTHER: &str = "other";
/// Of a packet that wasn't looked at, since too many came at once.
pub const TOO_MUCH: &str = "too much to look at";

/// The names of a text's fields and types in azalea's code. A key in an error can be the server's
/// own, so a name that isn't here is left out.
const NAMES: [&str; 46] = [
    "FormattedTextCodec",
    "TextComponent",
    "TranslatableComponent",
    "KeybindComponent",
    "ScoreComponent",
    "SelectorComponent",
    "NbtComponent",
    "ObjectComponent",
    "text",
    "extra",
    "translate",
    "with",
    "fallback",
    "keybind",
    "score",
    "name",
    "objective",
    "selector",
    "separator",
    "nbt",
    "interpret",
    "plain",
    "source",
    "entity",
    "block",
    "storage",
    "object",
    "atlas",
    "sprite",
    "player",
    "hat",
    "color",
    "shadow_color",
    "bold",
    "italic",
    "underlined",
    "strikethrough",
    "obfuscated",
    "insertion",
    "font",
    "click_event",
    "hover_event",
    "action",
    "value",
    "contents",
    "id",
];

/// What one of azalea's error lines says; `None` for a line that isn't of a packet.
pub fn fault(message: &str) -> Option<Fault> {
    let fault = |packet: &str, kind, field| {
        Some(Fault {
            packet: packet.to_owned(),
            kind,
            field,
        })
    };
    // The name is the word the rest begins with, and a constant of azalea's.
    let name = |rest: &str| {
        let name = rest.split([' ', ':']).next().unwrap_or_default();
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let known = !name.is_empty() && name.chars().all(is_name);
        if known { name } else { UNNAMED }.to_owned()
    };
    if message.starts_with("Error during authentication") {
        return fault(NO_SESSION, OTHER, None);
    }
    if let Some(error) = message.strip_prefix("Error reading packet from Client: ") {
        // An I/O error is the connection's end.
        return fault(UNNAMED, FRAME, None).filter(|_| !error.starts_with("IoError"));
    }
    let error = message.strip_prefix("Error reading packet: ")?;
    if let Some(rest) = error.strip_prefix("Leftover data after reading packet ") {
        return fault(&name(rest), LEFT, None);
    }
    if let Some(rest) = error.strip_prefix("Error reading packet ") {
        let (kind, field) = rest
            .split_once("): ")
            .map_or((OTHER, None), |(_, error)| why(error));
        return fault(&name(rest), kind, field);
    }
    let unknown = error.starts_with("Unknown packet id ");
    fault(UNNAMED, if unknown { PACKET } else { OTHER }, None)
}

/// The kind of an error of azalea's reader, and the field or the type it names.
pub fn why(error: &str) -> (&'static str, Option<&'static str>) {
    // How the texts of `BufReadErrorRepr` and of simdnbt's errors begin.
    const TEXTS: [(&str, &str); 11] = [
        ("Invalid Var", RANGE),
        ("Invalid UTF-8", UTF8),
        ("The received ", LENGTH),
        ("Unexpected enum variant ", VARIANT),
        ("The recursion depth limit ", DEEP),
        ("Tried to read NBT tag with too high complexity", DEEP),
        ("Tried to read ", SHORT),
        ("Error reading bytes", SHORT),
        ("failed to fill whole buffer", SHORT),
        ("Unexpected end of data", SHORT),
        ("Unknown tag id ", TAG),
    ];
    let text = TEXTS.iter().find(|(text, _)| error.starts_with(text));
    if let Some((_, kind)) = text {
        return (kind, None);
    }

    // The codec's errors: the keys on the way, then what went wrong, or what went wrong with each
    // variant it tried: `[("Type", …ReadError: key -> Type -> key -> Kind), …]`.
    let mut path = Vec::new();
    let mut rest = error;
    while let Some((key, inner)) = rest
        .strip_prefix("WhileReadingKey(\"")
        .and_then(|rest| rest.split_once("\", "))
    {
        path.push(key);
        rest = inner;
    }
    let Some(variants) = rest.strip_prefix("NoVariantsMatched([") else {
        return leaf(&path, rest).1;
    };
    let mut variants = variants.split("\", azalea_codec::error::ReadError: ");
    let last_type = |text| str::rsplit_once(text, "(\"").map_or("", |(_, name)| name);
    let mut variant = variants.next().map_or("", last_type);
    let mut best = (isize::MIN, (OTHER, None));
    for error in variants {
        let mut steps: Vec<&str> = path.clone();
        steps.push(variant);
        let mut last = error;
        while let Some((step, rest)) = last.split_once(" -> ").filter(|(step, _)| !is_leaf(step)) {
            steps.push(step);
            last = rest;
        }
        let found = leaf(&steps, last);
        // The first of those that say the most, as azalea's own error does.
        if found.0 > best.0 {
            best = found;
        }
        variant = last_type(error);
    }
    best.1
}

/// Whether an error's text says here what went wrong, not on the way to what.
fn is_leaf(text: &str) -> bool {
    let kind = text.split(['(', ' ', '{']).next().unwrap_or_default();
    let kinds = [
        "NumberTooBig",
        "MissingKey",
        "UnknownKey",
        "MismatchedLiteral",
        "Custom",
    ];
    kinds.contains(&kind)
}

/// How much an error at the end of `path` says, its kind and its field. As azalea weighs them, but
/// that a list which was tried and is none says no more than a missing key: that's how every text
/// begins that no variant takes.
fn leaf(path: &[&str], error: &str) -> (isize, (&'static str, Option<&'static str>)) {
    let known = |name: &str| {
        let name = name
            .strip_prefix("Vec < ")
            .map_or(name, |name| name.trim_end_matches(" >"));
        NAMES.into_iter().find(|known| *known == name)
    };
    let field = path.iter().rev().find_map(|step| known(step));
    let quoted = |text: &str| text.split('"').next().and_then(known);
    let (says, fault) = if error.starts_with("NumberTooBig(") {
        (10, (RANGE, field))
    } else if let Some(key) = error.strip_prefix("MissingKey(\"") {
        (1, (MISSING, quoted(key)))
    } else if error.starts_with("UnknownKey(\"extra\")") {
        // So azalea reports a fault in one of these.
        (10, (PART, Some("extra")))
    } else if let Some(key) = error.strip_prefix("UnknownKey(\"") {
        (10, (KEY, quoted(key)))
    } else if error.starts_with("MismatchedLiteral") {
        (-10, (VARIANT, field))
    } else if let Some(words) = error.strip_prefix("Custom(\"") {
        match words.split('"').next().unwrap_or_default() {
            "not a list" if path.last().is_some_and(|step| step.starts_with("Vec <")) => {
                (1, (VARIANT, field))
            }
            "not a list" | "not a map" | "not a number" | "not a string" | "not a char"
            | "not a boolean" => (10, (TYPE, field)),
            "not a color" => (10, (VARIANT, field)),
            words if words.starts_with("wrong array length") => (10, (LENGTH, field)),
            _ => (10, (OTHER, field)),
        }
    } else {
        (10, (OTHER, field))
    };
    (says + path.len().cast_signed(), fault)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use azalea::{
        buf::Ctx,
        protocol::{packets::game::ClientboundGamePacket, read::deserialize_packet},
    };

    use super::*;
    use crate::repair::{first_unread, tests::shadowed};

    /// The line azalea logs of a packet it can't read.
    fn logged(packet: &[u8]) -> String {
        let packet: Result<ClientboundGamePacket, _> =
            deserialize_packet(Ctx::default(), &mut Cursor::new(packet));
        format!("Error reading packet: {}", packet.unwrap_err())
    }

    #[test]
    fn a_fault_is_a_packet_a_kind_and_a_field() {
        // An action bar's text: a compound with these entries.
        let text = |entries: &[u8]| [b"Z\x0a", entries, b"\x00"].concat();
        let color = b"\x08\x00\x05color\x00\x03Bob";
        let deep = text(&b"\x0a\x00\x01a".repeat(600));
        let mut wrong = Vec::new();
        for (packet, name, kind, field) in [
            // The user's run: the texts of a team, a score, and the server's own message.
            (
                [b"p\x01t\x02".as_slice(), &shadowed("Bob", -1)].concat(),
                "set_player_team",
                RANGE,
                Some("shadow_color"),
            ),
            (
                [b"q\x01a\x03hud\x05\x01".as_slice(), &shadowed("Bob", -1)].concat(),
                "set_score",
                RANGE,
                Some("shadow_color"),
            ),
            (
                [b"Y".as_slice(), &shadowed("Bob", -16_777_216), b"\x00"].concat(),
                "server_data",
                RANGE,
                Some("shadow_color"),
            ),
            // The same in a part of the text, and in a number's style.
            (
                [
                    b"Z\x0a\x08\x00\x04text\x00\x00\x09\x00\x05extra\x0a\x00\x00\x00\x01",
                    &shadowed("Bob", -1)[1..],
                    b"\x00",
                ]
                .concat(),
                "set_action_bar_text",
                PART,
                Some("extra"),
            ),
            (
                b"q\x01a\x03hud\x05\x00\x01\x01\x0a\x03\x00\x0cshadow_color\xff\0\0\0\x00".to_vec(),
                "set_score",
                RANGE,
                Some("shadow_color"),
            ),
            // An icon, by itself and in a part.
            (
                text(b"\x08\x00\x06sprite\x00\x03a:b"),
                "set_action_bar_text",
                VARIANT,
                Some("FormattedTextCodec"),
            ),
            (
                text(
                    b"\x08\x00\x04text\x00\x00\x09\x00\x05extra\x0a\x00\x00\x00\x01\
                      \x08\x00\x06sprite\x00\x03a:b\x00",
                ),
                "set_action_bar_text",
                PART,
                Some("extra"),
            ),
            (
                text(b"\x0a\x00\x05score\x08\x00\x09objective\x00\x03Bob\x00"),
                "set_action_bar_text",
                MISSING,
                Some("name"),
            ),
            (
                text(&[b"\x08\x00\x04text\x00\x00".as_slice(), color].concat()),
                "set_action_bar_text",
                VARIANT,
                Some("color"),
            ),
            (
                text(b"\x03\x00\x04text\x00\x00\x00\x07"),
                "set_action_bar_text",
                TYPE,
                Some("text"),
            ),
            (
                text(b"\x08\x00\x04text\x00\x00\x08\x00\x0cshadow_color\x00\x03Bob"),
                "set_action_bar_text",
                TYPE,
                Some("shadow_color"),
            ),
            (
                b"Z\x03\0\0\0\x07".to_vec(),
                "set_action_bar_text",
                TYPE,
                Some("TextComponent"),
            ),
            // A key of the server's own is never a field.
            (
                b"q\x01a\x03hud\x05\x00\x01\x01\x0a\x01\x00\x03Bob\x01\x00".to_vec(),
                "set_score",
                KEY,
                None,
            ),
            (b"q\x01a\x03hud".to_vec(), "set_score", SHORT, None),
            (b"q\x09Bob".to_vec(), "set_score", SHORT, None),
            (
                b"Z\x0a\x08\x00\x04te".to_vec(),
                "set_action_bar_text",
                SHORT,
                None,
            ),
            (
                b"Z\x08\x00\x03Bob\x07".to_vec(),
                "set_action_bar_text",
                LEFT,
                None,
            ),
            (
                [b"\x0a".as_slice(), &[7; 16], b"\x09"].concat(),
                "boss_event",
                VARIANT,
                None,
            ),
            (b"q\xff\xff\xff\x7fBob".to_vec(), "set_score", LENGTH, None),
            (b"q\x04Bob\xff".to_vec(), "set_score", UTF8, None),
            (b"Z\x20".to_vec(), "set_action_bar_text", TAG, None),
            (deep, "set_action_bar_text", DEEP, None),
            (b"\xff\x7f".to_vec(), UNNAMED, PACKET, None),
        ] {
            let message = logged(&packet);
            let expected = Fault {
                packet: name.to_owned(),
                kind,
                field,
            };
            let fault = fault(&message);
            if fault.as_ref() != Some(&expected) {
                wrong.push(format!("{message}: {fault:?}, not {expected:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// azalea's own error says of a text's part only that it couldn't read it.
    #[test]
    fn the_fault_of_a_texts_part_is_the_parts_own() {
        // The text `{text: "", extra: [part, …]}`, and one with the part as a translation's.
        let list = |key: &[u8], kind: u8, parts: &[&[u8]]| {
            let count = u32::try_from(parts.len()).unwrap().to_be_bytes();
            [
                b"\x09\x00".as_slice(),
                key,
                &[kind],
                &count,
                &parts.concat(),
            ]
            .concat()
        };
        let extra = |parts: &[&[u8]]| {
            let parts = list(b"\x05extra", 10, parts);
            [b"\x08\x00\x04text\x00\x00".as_slice(), &parts, b"\x00"].concat()
        };
        let translated = |kind: u8, parts: &[&[u8]]| {
            let parts = list(b"\x04with", kind, parts);
            [
                b"\x08\x00\x09translate\x00\x01k".as_slice(),
                &parts,
                b"\x00",
            ]
            .concat()
        };
        let shadow = shadowed("Bob", -1)[1..].to_vec();
        let fine = shadowed("Bob", 0)[1..].to_vec();
        let icon = b"\x08\x00\x06sprite\x00\x03a:b\x00".as_slice();
        let color = b"\x08\x00\x04text\x00\x00\x08\x00\x05color\x00\x03Bob\x00".as_slice();
        // A number and a string among compounds, as a list of several types holds them.
        let (number, word) = (
            b"\x03\x00\x00\0\0\0\x07\x00",
            b"\x08\x00\x00\x00\x03Bob\x00",
        );
        let shadowed = Some((RANGE, Some("shadow_color")));
        let mut wrong = Vec::new();
        for (text, expected) in [
            (extra(&[&fine, &shadow]), shadowed),
            (extra(&[word, &extra(&[&extra(&[&shadow])])]), shadowed),
            (translated(10, &[number, word, &shadow]), shadowed),
            (extra(&[icon]), Some((VARIANT, Some("FormattedTextCodec")))),
            (extra(&[&fine, color]), Some((VARIANT, Some("color")))),
            // Nothing at fault.
            (
                extra(&[&fine, word, &translated(10, &[number, word])]),
                None,
            ),
            (translated(3, &[&[0, 0, 0, 7]]), None),
        ] {
            let packet = [b"Z\x0a".as_slice(), &text].concat();
            let fault = first_unread("set_action_bar_text", &packet).map(|error| why(&error));
            if fault != expected {
                wrong.push(format!("{text:?}: {fault:?}, not {expected:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_line_of_another_form_is_another_fault_or_none() {
        let of = |line: &str| fault(line).map(|fault| (fault.packet, fault.kind, fault.field));
        let unnamed = |kind| Some((UNNAMED.to_owned(), kind, None));
        for (line, fault) in [
            ("Error reading packet: private", unnamed(OTHER)),
            (
                "Error reading packet: Error reading packet a private text",
                Some(("a".to_owned(), OTHER, None)),
            ),
            (
                "Error reading packet: Error reading packet Bob! (id 7): x",
                unnamed(OTHER),
            ),
            (
                "Error reading packet from Client: Decompress { source: private }",
                unnamed(FRAME),
            ),
            // The connection's end, which is no packet.
            (
                "Error reading packet from Client: IoError { source: private }",
                None,
            ),
            (
                "Error during authentication: private",
                Some((NO_SESSION.to_owned(), OTHER, None)),
            ),
            ("anything else", None),
        ] {
            assert_eq!(of(line), fault, "{line}");
        }
    }
}
