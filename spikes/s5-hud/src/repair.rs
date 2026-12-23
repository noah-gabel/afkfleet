//! Repairs the HUD's and the tab list's packets azalea can't read. Two things in a text make its
//! reader drop the whole packet, and a scoreboard's line or every player's name with it:
//!
//! - **An icon** (an object component: a sprite, a player's head), which it takes only in a form no
//!   server sends. A text like `[sprite minecraft:block/stone]` is put in its place.
//! - **A shadow's colour** with an alpha of 128 or more. A server writes its 32 bits as a signed
//!   number, so it's negative, and azalea reads an unsigned one. The same 32 bits are put there as
//!   an unsigned number, and `record` writes the signed one into the raw log again.
//!
//! azalea then reads the rest.

use std::io::Cursor;

use azalea::{
    FormattedText,
    buf::{AzBuf as _, Ctx},
};

/// The packet's bytes, its ID first, with every icon as a text and every shadow's colour as azalea
/// takes it; `None` for a packet that isn't in `copy`, or doesn't read as `name`'s layout.
pub fn repair(name: &str, packet: &[u8]) -> Option<Vec<u8>> {
    copy(name, packet, true).map(|packet| packet.out)
}

/// azalea's error of the first text in the packet that it can't read, though it can read all the
/// texts in it. Of a fault in a text's part, its error of the packet says only that there is one.
pub fn first_unread(name: &str, packet: &[u8]) -> Option<String> {
    copy(name, packet, false)?.unread
}

/// Copies a packet of the HUD, the tab list's or the server's own data (which isn't logged, but
/// can have the same fault), and repairs its texts or asks azalea about each.
fn copy<'a>(name: &str, packet: &'a [u8], repair: bool) -> Option<Packet<'a>> {
    let mut packet = Packet {
        rest: packet,
        out: Vec::with_capacity(packet.len()),
        repair,
        unread: None,
    };
    packet.varint()?;
    match name {
        "set_score" => {
            packet.string()?;
            packet.string()?;
            packet.varint()?;
            if packet.byte()? == 1 {
                packet.text()?;
            }
            packet.number_format()?;
        }
        "set_objective" => {
            packet.string()?;
            if matches!(packet.byte()?, 0 | 2) {
                packet.text()?;
                packet.varint()?;
                packet.number_format()?;
            }
        }
        "set_player_team" => {
            packet.string()?;
            if matches!(packet.byte()?, 0 | 2) {
                for _ in 0..3 {
                    packet.text()?;
                }
            }
        }
        "boss_event" => {
            packet.bytes(16)?;
            if matches!(packet.varint()?, 0 | 3) {
                packet.text()?;
            }
        }
        "tab_list" => {
            packet.text()?;
            packet.text()?;
        }
        "set_action_bar_text" | "system_chat" | "server_data" => packet.text()?,
        "player_info_update" => {
            packet.players()?;
            // Its names are what the summary takes out, so a layout that isn't sure is no layout.
            if !packet.rest.is_empty() {
                return None;
            }
        }
        _ => return None,
    }
    packet.bytes(packet.rest.len())?;
    Some(packet)
}

/// azalea's error of a text it can't read.
fn error(text: &[u8]) -> Option<String> {
    #[cfg(test)]
    tests::HANDED.set(tests::HANDED.get() + text.len());
    let read = FormattedText::azalea_read(Ctx::default(), &mut Cursor::new(text));
    read.err().map(|error| error.to_string())
}

/// How deep vanilla lets NBT nest.
const MAX_DEPTH: usize = 512;

const END: u8 = 0;
const INT: u8 = 3;
const LONG: u8 = 4;
const STRING: u8 = 8;
const LIST: u8 = 9;
const COMPOUND: u8 = 10;

/// The payloads of two texts without a word: hardly any list or compound that is a text is shorter.
const EMPTY_LIST: &[u8] = b"\0\0\0\0\0";
const EMPTY_TEXT: &[u8] = b"\x08\x00\x04text\x00\x00\x00";

/// A packet that is copied field by field. Every step ends the repair at a missing byte.
struct Packet<'a> {
    rest: &'a [u8],
    /// The repaired copy; else what's left to ask azalea about.
    out: Vec<u8>,
    /// Whether its texts are repaired; else azalea is asked about each, and its first error kept.
    repair: bool,
    unread: Option<String>,
}

impl<'a> Packet<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (bytes, rest) = self.rest.split_at_checked(count)?;
        self.rest = rest;
        self.out.extend_from_slice(bytes);
        Some(bytes)
    }

    fn byte(&mut self) -> Option<u8> {
        self.bytes(1)?.first().copied()
    }

    fn varint(&mut self) -> Option<u32> {
        let mut value = 0;
        for shift in (0..35).step_by(7) {
            let byte = self.byte()?;
            value |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn string(&mut self) -> Option<()> {
        let length = usize::try_from(self.varint()?).ok()?;
        self.bytes(length).map(drop)
    }

    /// Whether something optional follows.
    fn flag(&mut self) -> Option<bool> {
        self.byte().map(|flag| flag != 0)
    }

    /// The tab list's entries: a bit for each action, then of every player what those say, in the
    /// actions' order.
    fn players(&mut self) -> Option<()> {
        let actions = self.byte()?;
        let has = |action: u32| actions >> action & 1 == 1;
        for _ in 0..self.varint()? {
            self.bytes(16)?;
            // Added: the name, and the profile's properties, each with a signature or none.
            if has(0) {
                self.string()?;
                for _ in 0..self.varint()? {
                    self.string()?;
                    self.string()?;
                    if self.flag()? {
                        self.string()?;
                    }
                }
            }
            // The chat session: its ID, when it expires, its key and the key's signature.
            if has(1) && self.flag()? {
                self.bytes(16 + 8)?;
                self.string()?;
                self.string()?;
            }
            // The game mode, whether it's listed, the latency.
            if has(2) {
                self.varint()?;
            }
            if has(3) {
                self.byte()?;
            }
            if has(4) {
                self.varint()?;
            }
            if has(5) && self.flag()? {
                self.text()?;
            }
            // The place in the list, whether a hat is shown.
            if has(6) {
                self.varint()?;
            }
            if has(7) {
                self.byte()?;
            }
        }
        Some(())
    }

    /// A styled format (the second kind) holds a text's style, a fixed one (the third) a text.
    fn number_format(&mut self) -> Option<()> {
        if self.byte()? == 0 {
            return Some(());
        }
        match self.varint()? {
            1 => match self.byte()? {
                END => Some(()),
                kind => self.payload(kind, 0),
            },
            2 => self.text(),
            _ => Some(()),
        }
    }

    /// A component: one NBT tag without a name.
    fn text(&mut self) -> Option<()> {
        match self.byte()? {
            END => Some(()),
            kind => self.text_payload(kind, 0),
        }
    }

    /// A text's payload. Its parts come first, so azalea's first error is of the innermost text.
    /// A part azalea was asked about is an empty text in what it's asked next: together that is
    /// less than three times the packet, however deep a server nests its texts.
    fn text_payload(&mut self, kind: u8, depth: usize) -> Option<()> {
        let start = self.out.len();
        match kind {
            LIST => self.texts(depth)?,
            _ => self.payload(kind, depth)?,
        }
        let text = self.out.get(start..)?;
        // Any other kind can be a translation's number. A list of several types holds each of them
        // as a compound's one entry without a name.
        let is_text = kind == LIST || kind == COMPOUND && text.get(1..3) != Some(&[0, 0]);
        if is_text && !self.repair && self.unread.is_none() {
            let text = [&[kind], text].concat();
            self.unread = error(&text);
            // So it's read once, not again in every text around it.
            self.out.truncate(start);
            self.out.extend_from_slice(match kind {
                LIST => EMPTY_LIST,
                _ => EMPTY_TEXT,
            });
        }
        Some(())
    }

    /// The payload of a list of texts.
    fn texts(&mut self, depth: usize) -> Option<()> {
        if depth >= MAX_DEPTH {
            return None;
        }
        let kind = self.byte()?;
        for _ in 0..self.length()? {
            self.text_payload(kind, depth + 1)?;
        }
        Some(())
    }

    fn payload(&mut self, kind: u8, depth: usize) -> Option<()> {
        match kind {
            1 => self.bytes(1).map(drop),
            2 => self.bytes(2).map(drop),
            INT | 5 => self.bytes(4).map(drop),
            LONG | 6 => self.bytes(8).map(drop),
            7 => self.array(1),
            11 => self.array(4),
            12 => self.array(8),
            STRING => self.nbt_string().map(drop),
            LIST if depth < MAX_DEPTH => {
                let kind = self.byte()?;
                for _ in 0..self.length()? {
                    self.payload(kind, depth + 1)?;
                }
                Some(())
            }
            COMPOUND if depth < MAX_DEPTH => self.compound(depth),
            _ => None,
        }
    }

    fn length(&mut self) -> Option<usize> {
        let length = i32::from_be_bytes(self.bytes(4)?.try_into().ok()?);
        usize::try_from(length).ok()
    }

    fn array(&mut self, size: usize) -> Option<()> {
        let length = self.length()?.checked_mul(size)?;
        self.bytes(length).map(drop)
    }

    fn nbt_string(&mut self) -> Option<&'a [u8]> {
        let length = u16::from_be_bytes(self.bytes(2)?.try_into().ok()?);
        self.bytes(usize::from(length))
    }

    /// An icon is a compound with a `sprite` or a `player`: it gets a `text` too, and azalea
    /// reads it as one and drops the keys a text doesn't have.
    fn compound(&mut self, depth: usize) -> Option<()> {
        let mut icon = None;
        loop {
            let entry = self.out.len();
            let kind = self.byte()?;
            if kind == END {
                break;
            }
            let name = self.nbt_string()?;
            let value = self.rest;
            match name {
                b"extra" | b"with" if kind == LIST => self.texts(depth + 1)?,
                _ => self.payload(kind, depth + 1)?,
            }
            let value = value.get(..value.len() - self.rest.len())?;
            match name {
                _ if !self.repair => {}
                b"sprite" if kind == STRING => {
                    icon = Some([b"[sprite ", value.get(2..)?, b"]"].concat());
                }
                b"player" => icon = Some(b"[player head]".to_vec()),
                b"shadow_color" => self.shadow(entry, kind, value),
                _ => {}
            }
        }
        if let Some(icon) = icon {
            // In front of the end's own byte.
            self.out.pop();
            self.out.push(STRING);
            self.out.extend_from_slice(b"\x00\x04text");
            self.out
                .extend_from_slice(&u16::try_from(icon.len()).ok()?.to_be_bytes());
            self.out.extend_from_slice(&icon);
            self.out.push(END);
        }
        Some(())
    }

    /// Writes the shadow's colour that begins at `entry` anew if azalea can't read it: a negative
    /// one as the long of the same 32 bits. A server writes no other form than the int, though a
    /// client takes a list of four numbers too: such a one is left out.
    fn shadow(&mut self, entry: usize, kind: u8, value: &[u8]) {
        let negative = value.first().is_some_and(|first| *first >= 0x80);
        if kind == INT && !negative {
            return;
        }
        self.out.truncate(entry);
        if kind == INT {
            self.out.push(LONG);
            self.out.extend_from_slice(b"\x00\x0cshadow_color\0\0\0\0");
            self.out.extend_from_slice(value);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{cell::Cell, io::Cursor};

    use azalea::{
        buf::Ctx,
        protocol::{
            packets::{
                ProtocolPacket as _,
                game::{ClientboundGamePacket, c_set_player_team},
            },
            read::deserialize_packet,
        },
    };

    use super::*;

    thread_local! {
        /// How many bytes of single texts azalea was given to read, on this test's thread.
        pub(super) static HANDED: Cell<usize> = const { Cell::new(0) };
    }

    // As the harness sent them (Paper 26.4.1), uncompressed.
    const SPRITE: &[u8] = b"q\x06sprite\x03hud\x05\x01\x0a\x09\x00\x05extra\x0a\x00\x00\x00\x02\x08\x00\x06sprite\x00\x15minecraft:block/stone\x00\x08\x00\x00\x00\x09 Sprite 3\x00\x08\x00\x04text\x00\x00\x00\x01\x00";
    const ITEM: &[u8] = b"q\x04item\x03hud\x05\x01\x0a\x09\x00\x05extra\x0a\x00\x00\x00\x02\x08\x00\x05atlas\x00\x0fminecraft:items\x08\x00\x06sprite\x00\x16minecraft:item/diamond\x00\x08\x00\x00\x00\x07 Item 3\x00\x08\x00\x04text\x00\x00\x00\x01\x00";
    const HEAD: &[u8] = b"q\x04head\x03hud\x05\x01\x0a\x09\x00\x05extra\x0a\x00\x00\x00\x02\x0a\x00\x06player\x08\x00\x04name\x00\x07S5Other\x00\x00\x08\x00\x00\x00\x07 Head 3\x00\x08\x00\x04text\x00\x00\x00\x01\x00";
    /// An icon as a component of its own.
    const ICON: &[u8] = b"\x0a\x08\x00\x06sprite\x00\x03a:b\x08\x00\x05color\x00\x03red\x00";

    fn read(packet: &[u8]) -> Option<ClientboundGamePacket> {
        deserialize_packet(Ctx::default(), &mut Cursor::new(packet)).ok()
    }

    fn line(packet: &[u8]) -> (String, u32, String) {
        let repaired = repair("set_score", packet).expect("a packet to repair");
        let Some(ClientboundGamePacket::SetScore(score)) = read(&repaired) else {
            panic!("azalea doesn't read {repaired:?}");
        };
        (score.owner, score.score, score.display.unwrap().to_string())
    }

    /// A text with a shadow's colour, as a server writes it: an ARGB number in an NBT int, so one
    /// with an alpha of 128 or more is negative.
    pub(crate) fn shadowed(text: &str, color: i32) -> Vec<u8> {
        let mut nbt = b"\x0a\x08\x00\x04text".to_vec();
        nbt.extend(u16::try_from(text.len()).unwrap().to_be_bytes());
        nbt.extend(text.as_bytes());
        nbt.extend(b"\x03\x00\x0cshadow_color");
        nbt.extend(color.to_be_bytes());
        nbt.push(END);
        nbt
    }

    /// A style alone, as a number has one.
    pub(crate) fn style(shadow: i32) -> Vec<u8> {
        let color = shadow.to_be_bytes();
        [b"\x0a\x03\x00\x0cshadow_color".as_slice(), &color, &[END]].concat()
    }

    /// What the tool makes of a packet: azalea's reading of it, else of the repaired one, else
    /// azalea's error.
    fn tools(name: &str, packet: &[u8]) -> Result<ClientboundGamePacket, String> {
        assert!(
            packet.len() <= crate::longest(name),
            "{name} isn't looked at"
        );
        let read = |packet: &[u8]| {
            deserialize_packet::<ClientboundGamePacket>(Ctx::default(), &mut Cursor::new(packet))
        };
        read(packet).or_else(|error| {
            repair(name, packet)
                .and_then(|repaired| read(&repaired).ok())
                .ok_or_else(|| error.to_string())
        })
    }

    /// The colours of a shadow: none, black with an alpha of 63, black and white in full.
    const SHADOWS: [i32; 4] = [0, 0x3f00_0000, -16_777_216, -1];

    #[test]
    fn a_teams_prefix_is_read_whatever_its_shadows_colour() {
        let prefixes = SHADOWS.map(|color| {
            let packet = [
                b"p\x01t\x00\x08\x00\x01t".as_slice(),
                &shadowed("Label ", color),
                b"\x08\x00\x01s\x00\x00\x00\x03\x01\x01o",
            ]
            .concat();
            tools("set_player_team", &packet).map(|packet| {
                let ClientboundGamePacket::SetPlayerTeam(team) = packet else {
                    panic!("another packet");
                };
                let c_set_player_team::Method::Add((shown, _)) = team.method else {
                    panic!("not an added team");
                };
                shown.player_prefix.to_string()
            })
        });
        assert_eq!(
            prefixes,
            [const { "Label " }; 4].map(|text| Ok(text.to_owned()))
        );
    }

    #[test]
    fn a_scores_name_is_read_whatever_its_shadows_colour() {
        let names = SHADOWS.map(|color| {
            let text = shadowed("Label", color);
            let packet = [b"q\x01a\x03hud\x05\x01".as_slice(), &text, b"\x00"].concat();
            tools("set_score", &packet).map(|packet| {
                let ClientboundGamePacket::SetScore(score) = packet else {
                    panic!("another packet");
                };
                score.display.unwrap().to_string()
            })
        });
        assert_eq!(
            names,
            [const { "Label" }; 4].map(|text| Ok(text.to_owned()))
        );
    }

    /// The packets with a text the log takes, each with its text in every place one can stand.
    #[test]
    fn a_shadows_colour_is_repaired_wherever_a_text_can_stand() {
        let text = shadowed("Label", -1);
        let text = text.as_slice();
        let style = style(-1);
        let bar = [7; 16].as_slice();
        let packets: [(&str, &[&[u8]]); 14] = [
            ("set_score", &[b"q\x01a\x03hud\x05\x01", text, b"\x00"]),
            // Its number in a format of its own: styled, then fixed.
            ("set_score", &[b"q\x01a\x03hud\x05\x00\x01\x01", &style]),
            ("set_score", &[b"q\x01a\x03hud\x05\x00\x01\x02", text]),
            ("set_objective", &[b"m\x03hud\x00", text, b"\x00\x00"]),
            (
                "set_objective",
                &[b"m\x03hud\x02", text, b"\x00\x01\x01", &style],
            ),
            (
                "set_player_team",
                &[b"p\x01t\x00", text, text, text, b"\x00\x00\x00\x03\x00"],
            ),
            (
                "set_player_team",
                &[b"p\x01t\x02", text, text, text, b"\x00\x00\x00\x03"],
            ),
            (
                "boss_event",
                &[b"\x0a", bar, b"\x00", text, b"\0\0\0\0\x00\x00\x00"],
            ),
            ("boss_event", &[b"\x0a", bar, b"\x03", text]),
            ("tab_list", &[b"~", text, text]),
            ("set_action_bar_text", &[b"Z", text]),
            ("system_chat", &[b"}", text, b"\x01"]),
            ("player_info_update", &[b"H\x20\x01", bar, b"\x01", text]),
            // Deep in a text: its own parts and a translation's.
            (
                "set_action_bar_text",
                &[
                    b"Z\x0a\x08\x00\x04text\x00\x00\x09\x00\x05extra\x0a\x00\x00\x00\x01",
                    b"\x08\x00\x09translate\x00\x01k\x09\x00\x04with\x0a\x00\x00\x00\x01",
                    text.get(1..).unwrap(),
                    b"\x00\x00",
                ],
            ),
        ];
        let mut wrong = Vec::new();
        for (at, (name, parts)) in packets.into_iter().enumerate() {
            let packet = parts.concat();
            let before = read(&packet).is_some();
            let after = tools(name, &packet).map(|packet| packet.name().to_owned());
            if before || after.as_deref() != Ok(name) {
                wrong.push(format!("{at}: read before: {before}, after: {after:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// A client takes a shadow's colour as four numbers too. azalea doesn't, and no colour is
    /// worth the text.
    #[test]
    fn a_shadows_colour_of_another_form_is_left_out() {
        let text = b"\x0a\x08\x00\x04text\x00\x05Label\x09\x00\x0cshadow_color\x05\0\0\0\x04\0\0\0\0\0\0\0\0\0\0\0\0\x3f\x80\0\0\x00";
        let packet = [b"Z".as_slice(), text].concat();
        assert!(read(&packet).is_none());
        let Ok(ClientboundGamePacket::SetActionBarText(bar)) =
            tools("set_action_bar_text", &packet)
        else {
            panic!("azalea doesn't read it");
        };
        assert_eq!(bar.text.to_string(), "Label");
    }

    #[test]
    fn azalea_reads_a_lines_icons_only_after_the_repair() {
        assert!(
            [SPRITE, ITEM, HEAD]
                .iter()
                .all(|packet| read(packet).is_none())
        );

        let text = |owner: &str, text: &str| (owner.to_owned(), 5, text.to_owned());
        assert_eq!(
            line(SPRITE),
            text("sprite", "[sprite minecraft:block/stone] Sprite 3")
        );
        assert_eq!(
            line(ITEM),
            text("item", "[sprite minecraft:item/diamond] Item 3")
        );
        assert_eq!(line(HEAD), text("head", "[player head] Head 3"));
    }

    #[test]
    fn a_fixed_numbers_icon_is_repaired() {
        let packet = [b"q\x01a\x03hud\x05\x00\x01\x02".as_slice(), ICON].concat();
        let repaired = repair("set_score", &packet).expect("a packet to repair");
        let Some(ClientboundGamePacket::SetScore(score)) = read(&repaired) else {
            panic!("azalea doesn't read {repaired:?}");
        };
        assert!(format!("{:?}", score.number_format).contains("[sprite a:b]"));
    }

    #[test]
    fn a_teams_suffix_is_repaired_and_the_rest_stays() {
        let packet = [
            b"p\x01t\x00\x08\x00\x01t\x08\x00\x06Label ".as_slice(),
            ICON,
            b"\x00\x00\x00\x03\x01\x01o",
        ]
        .concat();
        let repaired = repair("set_player_team", &packet).expect("a packet to repair");
        let Some(ClientboundGamePacket::SetPlayerTeam(team)) = read(&repaired) else {
            panic!("azalea doesn't read {repaired:?}");
        };
        let c_set_player_team::Method::Add((shown, members)) = team.method else {
            panic!("not an added team");
        };
        assert_eq!(shown.player_prefix.to_string(), "Label ");
        assert_eq!(shown.player_suffix.to_string(), "[sprite a:b]");
        assert_eq!((shown.options, members), (3, vec!["o".to_owned()]));
    }

    /// Two players as they join, with everything a server can say of one: a signed and an unsigned
    /// property, a chat session, an icon in the display name. Its UUIDs, texts and keys are made up.
    fn joined() -> Vec<u8> {
        let mut packet = b"H\xff\x02".to_vec();
        packet.extend([1; 16]);
        packet.extend(b"\x09Some_Name\x02\x08textures\x03abc\x01\x03def\x01p\x01v\x00");
        packet.push(1);
        packet.extend([2; 16 + 8]);
        packet.extend(b"\x02ke\x03sig");
        // Survival, listed, a latency of 300 ms; then the display name, the order and the hat.
        packet.extend(b"\x00\x01\xac\x02\x01");
        packet.extend(ICON);
        packet.extend(b"\x07\x01");
        packet.extend([3; 16]);
        packet.extend(b"\x0bSecond_Name\x00\x00\x01\x00\x05\x00\x00\x00");
        packet
    }

    #[test]
    fn the_tab_lists_names_are_read_after_the_repair() {
        assert!(read(&joined()).is_none());

        let repaired = repair("player_info_update", &joined()).expect("a packet to repair");

        let Some(ClientboundGamePacket::PlayerInfoUpdate(players)) = read(&repaired) else {
            panic!("azalea doesn't read {repaired:?}");
        };
        let shown = |name: &Option<Box<azalea::FormattedText>>| {
            name.as_ref().map(std::string::ToString::to_string)
        };
        let entries: Vec<_> = players
            .entries
            .iter()
            .map(|entry| {
                let name = entry.profile.name.as_str();
                (
                    name,
                    shown(&entry.display_name),
                    entry.listed,
                    entry.list_order,
                )
            })
            .collect();
        assert_eq!(
            entries,
            [
                ("Some_Name", Some("[sprite a:b]".to_owned()), true, 7),
                ("Second_Name", None, false, 0),
            ]
        );
    }

    /// A later change of display names alone, and what the tool writes of a packet it can read.
    #[test]
    fn a_tab_list_packet_of_one_action_is_repaired_too() {
        let packet = [b"H\x20\x01".as_slice(), &[1; 16], b"\x01", ICON].concat();
        let repaired = repair("player_info_update", &packet).expect("a packet to repair");
        let packet = read(&repaired).expect("azalea reads it");
        assert_eq!(packet.name(), "player_info_update");
        assert!(format!("{packet:?}").contains("[sprite a:b]"));
    }

    #[test]
    fn a_cut_or_longer_tab_list_packet_is_left_alone() {
        let packet = joined();
        for end in 0..packet.len() {
            assert_eq!(
                repair("player_info_update", &packet[..end]),
                None,
                "cut at {end}"
            );
        }
        let longer = [packet, vec![0]].concat();
        assert_eq!(repair("player_info_update", &longer), None);
    }

    /// A server chooses how deep it nests, and the walk through a text is a recursion.
    #[test]
    fn a_text_nested_too_deep_is_left_alone() {
        for (kind, part) in [
            (LIST, b"\x09\0\0\0\x01".as_slice()),
            (COMPOUND, b"\x0a\x00\x01a".as_slice()),
            (COMPOUND, b"\x09\x00\x05extra\x0a\0\0\0\x01".as_slice()),
        ] {
            let packet = [&[b'Z', kind], part.repeat(500_000).as_slice()].concat();
            assert_eq!(repair("set_action_bar_text", &packet), None);
            assert_eq!(first_unread("set_action_bar_text", &packet), None);
        }
    }

    /// Texts that are all fine, in a packet with a byte too many: azalea is asked about each, and
    /// how much it's given to read must not grow with how deep they stand in each other.
    #[test]
    fn a_packets_texts_are_read_once_however_deep_they_nest() {
        let long = [
            b"\x08\x00\x04text\x03\xe8".as_slice(),
            &[b'a'; 1000],
            &[END],
        ]
        .concat();
        let part = b"\x08\x00\x04text\x00\x00\x09\x00\x05extra\x0a\0\0\0\x01".as_slice();
        let argument = b"\x08\x00\x09translate\x00\x01k\x09\x00\x04with\x0a\0\0\0\x01".as_slice();
        let mut wrong = Vec::new();
        for depth in [0, 1, 10, 200] {
            let nested = |open: &[u8]| {
                let open = open.repeat(depth);
                [b"\x0a", open.as_slice(), &long, &vec![END; depth]].concat()
            };
            // Lists in each other around one text, and small texts beside each other.
            let lists = [b"\x09", b"\x09\0\0\0\x01".repeat(depth).as_slice()].concat();
            let count = u32::try_from(depth).unwrap().to_be_bytes();
            let small = b"\x08\x00\x04text\x00\x00\x00".repeat(depth);
            for (shape, text) in [
                ("extra", nested(part)),
                ("with", nested(argument)),
                (
                    "lists",
                    [&lists, b"\x0a\0\0\0\x01".as_slice(), &long].concat(),
                ),
                ("many", [b"\x09\x0a", count.as_slice(), &small].concat()),
            ] {
                let bar = [b"Z", text.as_slice(), b"\x00"].concat();
                let tab = [b"H\x20\x01", [1; 16].as_slice(), b"\x01", &text, b"\x00"].concat();
                for (name, packet) in [("set_action_bar_text", bar), ("player_info_update", tab)] {
                    assert!(read(&packet).is_none(), "{name}, {shape}, {depth}");
                    HANDED.set(0);
                    let error = first_unread(name, &packet);
                    let (handed, size) = (HANDED.get(), packet.len());
                    if error.is_some() || handed < text.len() || handed > 3 * size {
                        wrong.push(format!(
                            "{name}, {shape}, {depth} deep: {handed} bytes read of {size}, {error:?}"
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn a_translated_texts_fallback_stays() {
        let text = b"\x0a\x08\x00\x09translate\x00\x01k\x08\x00\x08fallback\x00\x04Cash\x00";
        let packet = [b"X".as_slice(), text, b"\x01"].concat();
        assert_eq!(repair("system_chat", &packet), Some(packet));
    }

    #[test]
    fn a_cut_or_foreign_packet_is_left_alone() {
        for end in 0..SPRITE.len() - 1 {
            assert_eq!(repair("set_score", &SPRITE[..end]), None, "cut at {end}");
        }
        assert_eq!(repair("set_entity_data", SPRITE), None);
    }
}
