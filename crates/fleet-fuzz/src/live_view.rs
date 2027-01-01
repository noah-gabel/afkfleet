//! The target over the live view's messages as a viewer takes them (P18.9;
//! ADR-0076). The app gets them from the fleet's server, which carries them
//! unread from an agent, and what's in them a Minecraft server chose.
//!
//! One input is several messages, so that a picture can go wrong behind its
//! beginning: each is its length, two bytes with the lowest first, then as many
//! bytes as that, or what's left.
//!
//! What a viewer holds is asked for from outside, so chunks beyond the shown
//! area can't be counted here: fleet-core's own tests hold those.

use std::path::Path;

use fleet_core::live_view::{Code, Entity, FormError, Standing, Viewer, caps};

/// `live_view_message`: a viewer takes any messages or refuses them, holds no
/// more than a picture may have, and has nothing wrong behind a refusal: it
/// waits for the next picture.
///
/// # Panics
/// When a property breaks.
pub fn live_view_message(data: &[u8]) {
    let mut viewer = Viewer::new();
    for message in messages(data) {
        take(&mut viewer, message);
    }
    let names = (0..=u16::MAX).filter_map(|code| viewer.name(Code::from(code)));
    let holds = Holds {
        names: names.count(),
        ..Holds::of(&viewer)
    };
    assert_eq!(holds.too_much(), None);

    // The same beginning again, one byte longer than a message may be.
    let mut too_long = messages(data).next().unwrap_or_default().to_vec();
    too_long.resize(caps::MAX_INFLATED + 1, 0);
    take(&mut viewer, &too_long);
}

/// The messages in `data`.
fn messages(mut data: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::from_fn(move || {
        let (length, rest) = data.split_first_chunk()?;
        let length = usize::from(u16::from_le_bytes(*length));
        let (message, rest) = rest.split_at_checked(length).unwrap_or((rest, &[]));
        data = rest;
        Some(message)
    })
}

/// Hands `viewer` one message and holds what became of it.
fn take(viewer: &mut Viewer, message: &[u8]) {
    let before = viewer.standing();
    let taken = viewer.take(message);
    if let Err(refusal) = &taken {
        let _ = format!("{refusal} {refusal:?}");
    }
    assert_eq!(
        wrong(message.len(), before, &taken, viewer.standing()),
        None
    );
    assert_eq!(Holds::of(viewer).too_much(), None);
}

/// What's wrong with what a viewer made of a message of `length` bytes, if
/// anything.
fn wrong(
    length: usize,
    before: Standing,
    taken: &Result<Standing, FormError>,
    after: Standing,
) -> Option<&'static str> {
    if length > caps::MAX_INFLATED && *taken != Err(FormError::TooLong { bytes: length }) {
        return Some("a message that is too long was read");
    }
    let expected = match (taken, before) {
        (Ok(said), _) => *said,
        (Err(_), Standing::Following) => Standing::Behind,
        (Err(_), _) => before,
    };
    (after != expected).then_some("it doesn't stand where it should")
}

/// How much a viewer holds.
#[derive(Debug, Clone, Copy)]
struct Holds {
    standing: Standing,
    chunks: usize,
    heights: usize,
    entities: usize,
    block_entities: usize,
    /// Counted once an input: it takes a look at every code there is.
    names: usize,
    /// The characters of the longest name of an entity.
    entity_name: usize,
    /// The bytes and the entries of the largest open place.
    details: (usize, usize),
}

impl Holds {
    fn of(viewer: &Viewer) -> Self {
        let chunks = viewer.area().into_iter().flat_map(|area| area.chunks());
        let open = viewer.entities().map(Entity::details);
        let open = open.chain(viewer.block_entities().map(|one| &one.details));
        let sizes = open.map(|details| {
            let all = || (0..=u8::MAX).filter_map(|tag| details.get(tag));
            (all().map(<[u8]>::len).sum(), all().count())
        });
        let names = viewer.entities().filter_map(Entity::name);
        Self {
            standing: viewer.standing(),
            chunks: chunks.filter(|at| viewer.has_chunk(*at)).count(),
            heights: viewer.area().map_or(0, |area| area.heights().count()),
            entities: viewer.entities().count(),
            block_entities: viewer.block_entities().count(),
            names: 0,
            entity_name: names.map(|name| name.chars().count()).max().unwrap_or(0),
            details: sizes.fold((0, 0), |(bytes, entries): (usize, usize), one| {
                (bytes.max(one.0), entries.max(one.1))
            }),
        }
    }

    /// Of what it holds too much, if of anything.
    fn too_much(&self) -> Option<&'static str> {
        // A message that brings too many things is refused only once they were
        // put with the others, and a viewer that's behind takes no more: so
        // until the next picture it may hold one message's more than a picture
        // has.
        let times = if self.standing == Standing::Behind {
            2
        } else {
            1
        };
        let bounds = [
            (self.chunks, caps::MAX_CHUNKS, "chunks"),
            (self.heights, usize::from(caps::MAX_SECTIONS), "sections"),
            (self.entities, times * caps::MAX_ENTITIES, "entities"),
            (
                self.block_entities,
                times * caps::MAX_BLOCK_ENTITIES,
                "block entities",
            ),
            (self.names, caps::MAX_NAMES, "names"),
            (self.entity_name, caps::MAX_ENTITY_NAME, "an entity's name"),
            (self.details.0, caps::MAX_DETAIL_BYTES, "open bytes"),
            (self.details.1, caps::MAX_DETAILS, "open entries"),
        ];
        bounds
            .into_iter()
            .find_map(|(held, most, what)| (held > most).then_some(what))
    }
}

/// The form's golden files, by their names: read from their folder, never by
/// what's in them, since a release may change the form.
fn golden_files() -> Vec<(String, Vec<u8>)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fleet-core/src/live_view/golden");
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut files: Vec<_> = entries
        .filter_map(|entry| {
            let text = std::fs::read_to_string(entry.path()).ok()?;
            Some((entry.file_name().into_string().ok()?, of_hex(&text)))
        })
        .collect();
    files.sort();
    files
}

/// The bytes a golden file writes as hex, without what stands behind a `#`.
fn of_hex(text: &str) -> Vec<u8> {
    text.lines()
        .filter_map(|line| line.split('#').next())
        .flat_map(str::split_whitespace)
        .filter_map(|byte| u8::from_str_radix(byte, 16).ok())
        .collect()
}

/// An input of these messages.
fn input(messages: &[&[u8]]) -> Vec<u8> {
    let framed = messages.iter().map(|message| {
        let length = u16::try_from(message.len()).unwrap_or(u16::MAX);
        [&length.to_le_bytes(), *message].concat()
    });
    framed.collect::<Vec<_>>().concat()
}

/// The seeds of the target `name`; `None` for another one's. The golden files
/// with a number tell one picture, in order; each of the others stands in the
/// picture's place that it's written for, and behind the whole of it.
#[must_use]
pub fn seeds(name: &str) -> Option<Vec<Vec<u8>>> {
    if name != "live_view_message" {
        return None;
    }
    let files = golden_files();
    let (story, others): (Vec<_>, Vec<_>) = files
        .iter()
        .partition(|(name, _)| name.starts_with(|first: char| first.is_ascii_digit()));
    let story: Vec<&[u8]> = story.iter().map(|(_, bytes)| &bytes[..]).collect();
    let mut seeds = vec![input(&story)];
    for (_, other) in others {
        // Its place in the picture is the number behind its kind and the picture's.
        let place = other.get(5..).and_then(|rest| rest.first_chunk());
        let place = place.map_or(0, |place| u32::from_le_bytes(*place));
        let place = usize::try_from(place).unwrap_or(usize::MAX);
        let mut so_far = story.get(..place).unwrap_or(&story).to_vec();
        so_far.push(other);
        seeds.push(input(&so_far));
    }
    Some(seeds)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    /// A viewer that took every message of `data`.
    fn after(data: &[u8]) -> Viewer {
        let mut viewer = Viewer::new();
        for message in messages(data) {
            let _ = viewer.take(message);
        }
        viewer
    }

    /// Without this the target could check nothing: no picture begun, no file
    /// found.
    #[test]
    fn the_seeds_tell_a_picture_and_what_goes_wrong_in_one() {
        let seeds = seeds("live_view_message").unwrap();
        let count = golden_files().len();

        let followed = seeds
            .iter()
            .filter(|seed| after(seed).standing() == Standing::Following)
            .count();

        assert!(count > 10, "{count} golden files");
        assert!(after(&seeds[0]).area().is_some());
        assert_eq!(after(&seeds[0]).standing(), Standing::Following);
        // The odd ones are read, the bad ones aren't.
        assert!((2..seeds.len()).contains(&followed), "{followed}");
    }

    #[test]
    fn an_input_is_cut_into_its_messages() {
        let three = input(&[b"ab", b"", b"c"]);

        assert!(messages(&three).eq([&b"ab"[..], b"", b"c"]));
        // What's left, where a length says more.
        assert!(messages(&[9, 0, 1, 2]).eq([&[1, 2][..]]));
        assert_eq!(messages(&[1]).count(), 0);
    }

    const LONG: usize = caps::MAX_INFLATED + 1;

    #[rstest]
    #[case::read(9, Standing::Waiting, Ok(Standing::Following), Standing::Following)]
    #[case::refused(9, Standing::Following, Err(FormError::CutShort), Standing::Behind)]
    #[case::refused_while_waiting(
        9,
        Standing::Waiting,
        Err(FormError::CutShort),
        Standing::Waiting
    )]
    #[case::too_long(LONG, Standing::Behind, Err(FormError::TooLong { bytes: LONG }), Standing::Behind)]
    fn what_a_viewer_may_make_of_a_message_passes(
        #[case] length: usize,
        #[case] before: Standing,
        #[case] taken: Result<Standing, FormError>,
        #[case] after: Standing,
    ) {
        assert_eq!(wrong(length, before, &taken, after), None);
    }

    #[rstest]
    #[case::too_long(LONG, Ok(Standing::Following), "a message that is too long was read")]
    #[case::too_long_for_another_reason(
        LONG,
        Err(FormError::CutShort),
        "a message that is too long was read"
    )]
    #[case::refused_and_followed(9, Err(FormError::CutShort), "it doesn't stand where it should")]
    #[case::said_otherwise(9, Ok(Standing::Behind), "it doesn't stand where it should")]
    fn a_viewer_that_goes_on_following_fails(
        #[case] length: usize,
        #[case] taken: Result<Standing, FormError>,
        #[case] rule: &str,
    ) {
        let following = Standing::Following;

        assert_eq!(wrong(length, following, &taken, following), Some(rule));
    }

    const FULL: Holds = Holds {
        standing: Standing::Following,
        chunks: caps::MAX_CHUNKS,
        heights: caps::MAX_SECTIONS as usize,
        entities: caps::MAX_ENTITIES,
        block_entities: caps::MAX_BLOCK_ENTITIES,
        names: caps::MAX_NAMES,
        entity_name: caps::MAX_ENTITY_NAME,
        details: (caps::MAX_DETAIL_BYTES, caps::MAX_DETAILS),
    };

    #[test]
    fn a_viewer_with_a_full_picture_passes() {
        assert_eq!(FULL.too_much(), None);
    }

    #[rstest]
    #[case::chunks(Holds { chunks: FULL.chunks + 1, ..FULL }, "chunks")]
    #[case::sections(Holds { heights: FULL.heights + 1, ..FULL }, "sections")]
    #[case::entities(Holds { entities: FULL.entities + 1, ..FULL }, "entities")]
    #[case::entities_behind(
        Holds { standing: Standing::Behind, entities: 2 * FULL.entities + 1, ..FULL },
        "entities"
    )]
    #[case::block_entities(Holds { block_entities: FULL.block_entities + 1, ..FULL }, "block entities")]
    #[case::names(Holds { names: FULL.names + 1, ..FULL }, "names")]
    #[case::an_entitys_name(Holds { entity_name: FULL.entity_name + 1, ..FULL }, "an entity's name")]
    #[case::open_bytes(Holds { details: (FULL.details.0 + 1, 1), ..FULL }, "open bytes")]
    #[case::open_entries(Holds { details: (1, FULL.details.1 + 1), ..FULL }, "open entries")]
    fn a_viewer_with_one_too_many_fails(#[case] holds: Holds, #[case] what: &str) {
        assert_eq!(holds.too_much(), Some(what));
    }

    /// What's counted is what's there.
    #[test]
    fn a_viewers_holdings_are_counted() {
        let viewer = after(&seeds("live_view_message").unwrap()[0]);

        let holds = Holds::of(&viewer);

        assert_eq!(holds.entities, viewer.entities().count());
        assert_eq!(
            holds.heights,
            viewer.area().unwrap().heights().count(),
            "{holds:?}"
        );
    }
}
