//! Letters in another form: small capitals, full-width, mathematical, circled, raised. Servers
//! write names and addresses in them, and each stands for one plain letter in the Unicode tables,
//! so its code point would hide nothing.

/// A plain letter and its other forms that lie in no block of their own.
const FORMS: &[(char, &str)] = &[
    ('a', "ᴀᵃₐ"),
    ('b', "ʙᵇ"),
    ('c', "ᴄᶜ"),
    ('d', "ᴅᵈⅆ"),
    ('e', "ᴇᵉₑℯⅇ"),
    ('f', "ꜰᶠ"),
    ('g', "ɢᵍɡℊ"),
    ('h', "ʜʰₕℎ"),
    ('i', "ɪⁱᶦᵢℹⅈ"),
    ('j', "ᴊʲⱼⅉ"),
    ('k', "ᴋᵏₖ"),
    ('l', "ʟˡᶫₗℓ"),
    ('m', "ᴍᵐₘ"),
    ('n', "ɴⁿᶰₙ"),
    ('o', "ᴏᵒₒℴ"),
    ('p', "ᴘᵖₚ"),
    ('q', "ǫꞯ𐞥"),
    ('r', "ʀʳᵣ"),
    ('s', "ꜱˢₛ"),
    ('t', "ᴛᵗₜ"),
    ('u', "ᴜᵘᶸᵤ"),
    ('v', "ᴠᵛᵥ"),
    ('w', "ᴡʷ"),
    ('x', "ˣₓ"),
    ('y', "ʏʸ"),
    ('z', "ᴢᶻ"),
    ('A', "ᴬ"),
    ('B', "ᴮℬ"),
    ('C', "ℂℭ"),
    ('D', "ᴰⅅ"),
    ('E', "ᴱℰ"),
    ('F', "ℱ"),
    ('G', "ᴳ"),
    ('H', "ᴴℋℌℍ"),
    ('I', "ᴵℐℑ"),
    ('J', "ᴶ"),
    ('K', "ᴷ\u{212A}"),
    ('L', "ᴸℒ"),
    ('M', "ᴹℳ"),
    ('N', "ᴺℕ"),
    ('O', "ᴼ"),
    ('P', "ᴾℙ"),
    ('Q', "ℚ"),
    ('R', "ᴿℛℜℝ"),
    ('T', "ᵀ"),
    ('U', "ᵁ"),
    ('V', "ⱽ"),
    ('W', "ᵂ"),
    ('Z', "ℤℨ"),
];

/// A letter and what looks like it without being a form of it: with an accent, or of another
/// script. Names and addresses are searched as if these were the plain letter, but they're shown as
/// they are.
const LOOKALIKES: &[(char, &str)] = &[
    ('a', "àáâãäåāăąªаАαΑ"),
    ('b', "вВβΒ"),
    ('c', "çćĉċčсСϲ"),
    ('d', "ďđðԁ"),
    ('e', "èéêëēĕėęěеЕёЁєЄεΕ"),
    ('f', "ғҒ"),
    ('g', "ĝğġģԍ"),
    ('h', "ĥħнНһҺΗ"),
    ('i', "ìíîïĩīĭįıіІїЇιΙ"),
    ('j', "ĵјЈ"),
    ('k', "ķкКκΚ"),
    ('l', "ĺļľŀłӏ"),
    ('m', "мМΜ"),
    ('n', "ñńņňηΝ"),
    ('o', "òóôõöøōŏőºоОοΟ"),
    ('p', "рРρΡ"),
    ('q', "ԛϙ"),
    ('r', "ŕŗř"),
    ('s', "śŝşšșßѕЅ"),
    ('t', "ţťŧțтТτΤ"),
    ('u', "ùúûüũūŭůűųυ"),
    ('v', "ѵν"),
    ('w', "ŵԝω"),
    ('x', "хХχΧ"),
    ('y', "ýÿŷуУүΥ"),
    ('z', "źżžΖ"),
    // The dots, dashes and lines of an address or a name.
    ('.', "․·•∙⋅・。｡"),
    ('-', "‐‑‒–—−"),
    ('/', "⁄∕"),
];

fn find(table: &[(char, &str)], c: char) -> Option<char> {
    table
        .iter()
        .find(|(_, others)| others.contains(c))
        .map(|(plain, _)| *plain)
}

/// The character `at` places after `first`.
fn after(first: char, at: u32) -> Option<char> {
    char::from_u32(u32::from(first) + at)
}

/// The plain letter that `c` is another form of.
pub fn plain_letter(c: char) -> Option<char> {
    let code = u32::from(c);
    match code {
        ..=0xFF => None,
        // The mathematical alphabets, one after the other, each with its capitals first.
        0x1D400..=0x1D6A3 => match (code - 0x1D400) % 52 {
            at @ ..26 => after('A', at),
            at => after('a', at - 26),
        },
        0xFF21..=0xFF3A => after('A', code - 0xFF21),
        0xFF41..=0xFF5A => after('a', code - 0xFF41),
        // In brackets, circles and squares, and as the halves of a flag.
        0x249C..=0x24B5 => after('a', code - 0x249C),
        0x24B6..=0x24CF => after('A', code - 0x24B6),
        0x24D0..=0x24E9 => after('a', code - 0x24D0),
        0x1F110..=0x1F129 => after('A', code - 0x1F110),
        0x1F130..=0x1F149 => after('A', code - 0x1F130),
        0x1F150..=0x1F169 => after('A', code - 0x1F150),
        0x1F170..=0x1F189 => after('A', code - 0x1F170),
        0x1F1E6..=0x1F1FF => after('A', code - 0x1F1E6),
        _ => find(FORMS, c),
    }
}

/// `c` as names and addresses are searched: the plain letter or digit it is or looks like,
/// lower-case. Nothing for a character that takes no room of its own, a control character included.
pub fn searched(c: char) -> Option<char> {
    let code = u32::from(c);
    let plain = match code {
        0x09 | 0x0A | 0x0D | 0x20..=0x7E => c,
        ..=0x9F => return None,
        0xAD | 0x300..=0x36F | 0x180E | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0xFEFF => return None,
        0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xE0000..=0xE01EF => return None,
        0xB2 | 0xB3 => after('2', code - 0xB2)?,
        0xB9 => '1',
        0x2070 | 0x24EA => '0',
        0x2074..=0x2079 => after('4', code - 0x2074)?,
        0x2080..=0x2089 => after('0', code - 0x2080)?,
        0x2460..=0x2468 => after('1', code - 0x2460)?,
        0x2776..=0x277E => after('1', code - 0x2776)?,
        0x2780..=0x2788 => after('1', code - 0x2780)?,
        0x278A..=0x2792 => after('1', code - 0x278A)?,
        0x1D7CE..=0x1D7FF => after('0', (code - 0x1D7CE) % 10)?,
        // The full-width forms of all of ASCII.
        0xFF01..=0xFF5E => after('!', code - 0xFF01)?,
        _ => plain_letter(c).or_else(|| find(LOOKALIKES, c)).unwrap_or(c),
    };
    let lower = plain.to_lowercase().next().unwrap_or(plain);
    // A capital with an accent is in the table as its small letter.
    Some(find(LOOKALIKES, lower).unwrap_or(lower))
}
