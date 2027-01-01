//! The target over what the desktop app reads for the live view's textures
//! (P18.9; ADR-0077, ADR-0079): any bytes as a jar that passed its check, and
//! as what the app stored of one, which whoever can write the app's folder may
//! have written; and any names of block states, which a server picks.

use std::sync::LazyLock;

use fleet_textures::made_up::{STATES, Zip, blocks};
use fleet_textures::{Assets, JarIdentity, Pack};

use crate::lossy;

/// The made-up jar whose stored form is read, and whose blocks are asked for.
static JAR: LazyLock<Vec<u8>> = LazyLock::new(|| blocks().build());

/// What's read of [`JAR`].
static ASSETS: LazyLock<Option<Assets>> = LazyLock::new(|| {
    let jar = JarIdentity::made_up(&JAR).check(&JAR[..]).ok()?;
    jar.unpack().ok()
});

/// How many names one input asks for at most.
const NAMES: usize = 256;

/// `textures_jar`: any bytes are read or refused, as a jar and as its stored
/// form, and whatever is read gives a whole pack; any names have their records.
///
/// # Panics
/// When a property breaks.
pub fn textures_jar(data: &[u8]) {
    as_a_jar(data);
    as_a_stored_form(data);
    as_names(&lossy(data));
}

/// `data` as a jar that passed its check.
fn as_a_jar(data: &[u8]) {
    let identity = JarIdentity::made_up(data);
    let checked = identity.check(data);
    assert!(checked.is_ok(), "a jar isn't its own identity's");
    match checked.map(fleet_textures::ClientJar::unpack) {
        Ok(Ok(assets)) => gives_one_pack(&identity, &assets),
        Ok(Err(refusal)) => {
            let _ = format!("{refusal} {refusal:?}");
        }
        Err(_) => {}
    }
}

/// `data` as a whole stored file, and as the files in one whose head and
/// hashes are right, which chance never draws.
fn as_a_stored_form(data: &[u8]) {
    let identity = JarIdentity::made_up(&JAR);
    for stored in [data, &identity.sealed(data)[..]] {
        match identity.open_cache(stored) {
            Ok(assets) => gives_one_pack(&identity, &assets),
            Err(refusal) => {
                let _ = format!("{refusal} {refusal:?}");
            }
        }
    }
}

/// Each line of `text` as a block state's name, with a jar and without one.
fn as_names(text: &str) {
    let names: Vec<&str> = text.lines().take(NAMES).collect();
    let with_a_jar = ASSETS.as_ref().map(|assets| assets.pack(&names));
    for pack in [with_a_jar, Some(Pack::without_a_jar(&names))] {
        assert!(matches!(pack, Some(Ok(_))), "{NAMES} names are too many");
        if let Some(Ok(pack)) = pack {
            is_whole(pack.bytes(), names.len());
        }
    }
}

/// Holds what `assets` give: a whole pack, and the same one from what's stored
/// of them.
fn gives_one_pack(identity: &JarIdentity, assets: &Assets) {
    let pack = assets.pack(&STATES).ok();
    let stored = identity
        .open_cache(&assets.to_cache()[..])
        .ok()
        .and_then(|stored| stored.pack(&STATES).ok());
    is_the_same(pack.as_ref(), stored.as_ref());
    if let Some(pack) = &pack {
        is_whole(pack.bytes(), STATES.len());
    }
}

/// Holds that a jar and its stored form give the same pack.
fn is_the_same(from_the_jar: Option<&Pack>, from_the_stored: Option<&Pack>) {
    assert!(from_the_jar.is_some(), "a jar that was read gives no pack");
    assert!(
        from_the_jar == from_the_stored,
        "a stored jar gives another pack"
    );
}

/// Holds that `pack` is one of `states` states, as its layout says.
fn is_whole(pack: &[u8], states: usize) {
    assert_eq!(fault(pack, states), None);
}

/// The `N` bytes at `at`.
fn bytes<const N: usize>(from: &[u8], at: usize) -> Option<[u8; N]> {
    from.get(at..)?.first_chunk().copied()
}

/// The two-byte number at `at`.
fn short(from: &[u8], at: usize) -> Option<u16> {
    bytes(from, at).map(u16::from_le_bytes)
}

/// The four-byte number at `at`, as a size.
fn size(from: &[u8], at: usize) -> Option<usize> {
    let number = bytes(from, at).map(u32::from_le_bytes)?;
    usize::try_from(number).ok()
}

/// What's wrong with `pack` as a pack of `asked` states, if anything. It's
/// written from the layout's text in `pack.rs` alone, as the page's reader is.
fn fault(pack: &[u8], asked: usize) -> Option<&'static str> {
    if pack.first_chunk() != Some(b"AFKP") || bytes(pack, 4) != Some([1, 0, 16, 0]) {
        return Some("its mark or version");
    }
    let (Some(states), Some(faces), Some(pictures)) =
        (size(pack, 12), size(pack, 16), size(pack, 20))
    else {
        return Some("its counts");
    };
    if states != asked {
        return Some("as many states as were asked for");
    }
    let states_end = 64 + states * 16;
    let faces_end = states_end + faces * 48;
    let length = faces_end + pictures * 1024;
    if size(pack, 8) != Some(length) || pack.len() != length {
        return Some("its length");
    }
    let is_picture = |number: Option<u16>| number.is_some_and(|n| usize::from(n) < pictures);
    for fluid in [24, 26] {
        let number = short(pack, fluid);
        if number != Some(u16::MAX) && !is_picture(number) {
            return Some("a fluid's picture");
        }
    }
    let all_states = pack.get(64..states_end).unwrap_or_default();
    if !all_states.chunks(16).all(|state| state_holds(state, faces)) {
        return Some("a state");
    }
    let all_faces = pack.get(states_end..faces_end).unwrap_or_default();
    let holds = |face: &[u8]| face_holds(face) && is_picture(short(face, 40));
    if !all_faces.chunks(48).all(holds) {
        return Some("a face");
    }
    None
}

/// Whether a state's 16 bytes are what the layout allows, its faces among the
/// pack's `faces`.
fn state_holds(state: &[u8], faces: usize) -> bool {
    let (Some(first), Some(count)) = (size(state, 0), short(state, 4)) else {
        return false;
    };
    let count = usize::from(count);
    let Some([look, hides, _, _, _, see_through, fluid, height]) = bytes(state, 6) else {
        return false;
    };
    look <= 7
        && (count > 0) == (look == 1)
        && first + count <= faces
        && hides < 64
        && see_through < 2
        && fluid < 3
        && height < 9
        && (fluid == 0) == (height == 0)
}

/// Whether a face's 48 bytes are what the layout allows, its picture's number
/// aside.
fn face_holds(face: &[u8]) -> bool {
    let near = |at: usize| {
        let number = bytes(face, at * 2).map(i16::from_le_bytes);
        number.is_some_and(|number| (-4_096..=4_096).contains(&number))
    };
    let Some([shade, cull, tint, blend, plain, last]) = bytes(face, 42) else {
        return false;
    };
    (0..20).all(near)
        && shade < 6
        && (cull < 6 || cull == u8::MAX)
        && tint < 6
        && blend < 3
        && plain < 2
        && last == 0
}

/// The seeds of the target `name`; `None` for another one's.
#[must_use]
pub fn seeds(name: &str) -> Option<Vec<Vec<u8>>> {
    if name != "textures_jar" {
        return None;
    }
    let one_block = Zip::default()
        .file(
            "assets/minecraft/blockstates/stone.json",
            br#"{"variants": {"": {"model": "block/a"}}}"#,
        )
        .file(
            "assets/minecraft/models/block/a.json",
            br##"{"textures": {"a": "block/b"}, "elements": [{"from": [0, 0, 0], "to": [16, 8, 16],
                "faces": {"up": {"texture": "#a"}}}]}"##,
        )
        .file(
            "assets/minecraft/textures/block/b.png",
            &fleet_textures::made_up::png(16, 16, |x, y| {
                [fleet_textures::made_up::byte(x * y), 90, 60, 255]
            }),
        );
    Some(vec![
        JAR.clone(),
        one_block.build(),
        // The files of the stored form alone: the target writes the rest.
        stored_files(),
        STATES.join("\n").into_bytes(),
    ])
}

/// The bytes of [`JAR`]'s stored form between its head and its hash.
fn stored_files() -> Vec<u8> {
    let Some(assets) = ASSETS.as_ref() else {
        return Vec::new();
    };
    let stored = assets.to_cache();
    let around = assets.identity().sealed(&[]).len();
    // The hash at the end is 32 bytes, the head is what's left of `around`.
    let files = stored.get(around.saturating_sub(32)..stored.len().saturating_sub(32));
    files.unwrap_or_default().to_vec()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    /// Without this the target could check nothing: every jar refused.
    #[test]
    fn the_seeds_are_read() {
        let [whole, one_block, files, names] = &seeds("textures_jar").unwrap()[..] else {
            panic!("other seeds");
        };
        let identity = JarIdentity::made_up(&JAR);

        for jar in [whole, one_block] {
            let jar = JarIdentity::made_up(jar).check(&jar[..]).unwrap();
            let pack = jar.unpack().unwrap().pack(&STATES).unwrap();
            assert!(pack.counts().faces > 0);
        }
        let stored = identity.open_cache(&identity.sealed(files)[..]).unwrap();
        let whole = ASSETS.as_ref().unwrap().pack(&STATES).unwrap();
        assert_eq!(stored.pack(&STATES).unwrap(), whole);
        assert_eq!(lossy(names).lines().count(), STATES.len());
    }

    fn pack() -> Vec<u8> {
        let pack = ASSETS.as_ref().unwrap().pack(&STATES).unwrap();
        pack.bytes().to_vec()
    }

    #[test]
    fn a_pack_as_its_writer_makes_it_passes() {
        is_whole(&pack(), STATES.len());
    }

    /// The second state is stone, whose faces come first.
    const STONE: usize = 64 + 16;
    const FACE: usize = 64 + STATES.len() * 16;

    #[rstest]
    #[case::another_mark(0, b'B', "its mark or version")]
    #[case::another_version(4, 2, "its mark or version")]
    #[case::another_count(12, 19, "as many states as were asked for")]
    #[case::another_length(8, 1, "its length")]
    #[case::more_faces_than_there_are(16, 0, "its length")]
    #[case::waters_picture(25, 1, "a fluid's picture")]
    #[case::lavas_picture(27, 1, "a fluid's picture")]
    #[case::faces_behind_the_last(STONE + 2, 1, "a state")]
    #[case::faces_of_an_outline(STONE + 6, 2, "a state")]
    #[case::no_such_look(STONE + 6, 8, "a state")]
    #[case::no_such_side(STONE + 7, 64, "a state")]
    #[case::half_seen_through(STONE + 11, 2, "a state")]
    #[case::no_such_fluid(STONE + 12, 3, "a state")]
    #[case::a_fluid_of_no_height(STONE + 12, 1, "a state")]
    #[case::a_height_of_no_fluid(STONE + 13, 8, "a state")]
    #[case::a_corner_far_away(FACE + 1, 0x7f, "a face")]
    #[case::a_picture_that_isnt_there(FACE + 41, 1, "a face")]
    #[case::no_such_light(FACE + 42, 6, "a face")]
    #[case::no_such_neighbour(FACE + 43, 6, "a face")]
    #[case::no_such_colour(FACE + 44, 6, "a face")]
    #[case::no_such_drawing(FACE + 45, 3, "a face")]
    #[case::half_plain(FACE + 46, 2, "a face")]
    #[case::something_behind_it(FACE + 47, 1, "a face")]
    fn a_pack_with_one_byte_wrong_fails(
        #[case] at: usize,
        #[case] value: u8,
        #[case] rule: &'static str,
    ) {
        let mut pack = pack();
        assert_ne!(pack[at], value);

        pack[at] = value;

        assert_eq!(fault(&pack, STATES.len()), Some(rule));
    }

    #[test]
    fn a_pack_cut_off_fails() {
        let pack = pack();

        assert_eq!(fault(&pack[..20], STATES.len()), Some("its counts"));
        assert_eq!(
            fault(&pack[..pack.len() - 1], STATES.len()),
            Some("its length")
        );
    }

    #[test]
    #[should_panic(expected = "a state")]
    fn the_target_stops_at_a_pack_that_isnt_whole() {
        let mut pack = pack();
        pack[STONE + 6] = 8;

        is_whole(&pack, STATES.len());
    }

    #[test]
    #[should_panic(expected = "a stored jar gives another pack")]
    fn a_stored_jar_with_another_pack_fails() {
        let assets = ASSETS.as_ref().unwrap();

        is_the_same(
            assets.pack(&STATES).ok().as_ref(),
            assets.pack(&STATES[..19]).ok().as_ref(),
        );
    }

    #[test]
    #[should_panic(expected = "a jar that was read gives no pack")]
    fn a_jar_without_a_pack_fails() {
        is_the_same(None, None);
    }
}
