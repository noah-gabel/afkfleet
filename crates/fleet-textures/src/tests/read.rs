//! A reader of the pack written from its layout's text alone, as the page's
//! will be: it takes none of the writer's constants. It also holds what must
//! be true of every pack.

use std::fmt::Write as _;

pub(crate) struct Seen {
    pub(crate) water: u16,
    pub(crate) lava: u16,
    colours: Vec<[u8; 4]>,
    pub(crate) states: Vec<SeenState>,
    pub(crate) faces: Vec<SeenFace>,
    /// Each 16 by 16 pixels.
    pub(crate) pictures: Vec<Vec<[u8; 4]>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeenState {
    pub(crate) first: usize,
    pub(crate) count: usize,
    pub(crate) look: u8,
    pub(crate) hides: u8,
    pub(crate) colour: [u8; 3],
    pub(crate) see_through: u8,
    pub(crate) fluid: (u8, u8),
    pub(crate) group: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeenFace {
    pub(crate) corners: Vec<[i16; 3]>,
    pub(crate) places: Vec<[i16; 2]>,
    pub(crate) picture: u16,
    pub(crate) shade: u8,
    pub(crate) cull: u8,
    pub(crate) tint: u8,
    pub(crate) blend: u8,
    /// Whether it may be drawn as one with others.
    pub(crate) plain: u8,
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

fn i16_at(bytes: &[u8], at: usize) -> i16 {
    i16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

fn u32_at(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

impl Seen {
    /// Reads a pack, and fails on one that isn't as its layout says.
    pub(crate) fn read(bytes: &[u8]) -> Self {
        assert_eq!(&bytes[..4], b"AFKP");
        assert_eq!((u16_at(bytes, 4), u16_at(bytes, 6)), (1, 16));
        assert_eq!(u32_at(bytes, 8), bytes.len());
        assert_eq!(u32_at(bytes, 28), 0);
        let counts = (u32_at(bytes, 12), u32_at(bytes, 16), u32_at(bytes, 20));
        let faces_at = 64 + counts.0 * 16;
        let pictures_at = faces_at + counts.1 * 48;
        assert_eq!(pictures_at + counts.2 * 1024, bytes.len());

        let states = bytes[64..faces_at].chunks(16).map(state).collect();
        let faces = bytes[faces_at..pictures_at].chunks(48).map(face).collect();
        let pictures = bytes[pictures_at..]
            .chunks(1024)
            .map(|picture| {
                let pixels = picture.chunks(4);
                pixels.map(|pixel| pixel.try_into().unwrap()).collect()
            })
            .collect();
        let seen = Self {
            water: u16_at(bytes, 24),
            lava: u16_at(bytes, 26),
            colours: bytes[32..64]
                .chunks(4)
                .map(|colour| colour.try_into().unwrap())
                .collect(),
            states,
            faces,
            pictures,
        };
        seen.holds();
        seen
    }

    /// The faces of the state with this number.
    pub(crate) fn faces_of(&self, state: usize) -> &[SeenFace] {
        let state = &self.states[state];
        &self.faces[state.first..state.first + state.count]
    }

    /// What's true of every pack, whatever it was made from.
    fn holds(&self) {
        let is_picture = |number: u16| usize::from(number) < self.pictures.len();
        for state in &self.states {
            assert!(state.look <= 7, "{state:?}");
            assert_eq!(state.count > 0, state.look == 1, "{state:?}");
            assert!(state.first + state.count <= self.faces.len(), "{state:?}");
            assert!(state.hides < 64 && state.see_through < 2, "{state:?}");
            let (fluid, height) = state.fluid;
            assert!(fluid < 3 && height < 9, "{state:?}");
            assert_eq!(fluid == 0, height == 0, "{state:?}");
        }
        for face in &self.faces {
            assert!(is_picture(face.picture), "{face:?}");
            assert!(
                face.shade < 6 && face.tint < 6 && face.blend < 3,
                "{face:?}"
            );
            assert!(face.cull < 6 || face.cull == 255, "{face:?}");
            for at in face
                .corners
                .iter()
                .flatten()
                .chain(face.places.iter().flatten())
            {
                assert!((-4_096..=4_096).contains(at), "{face:?}");
            }
        }
        assert!(self.colours.iter().all(|colour| colour[3] == 255));
        for fluid in [self.water, self.lava] {
            assert!(fluid == u16::MAX || is_picture(fluid));
        }
    }

    /// The pack as text, to read in a snapshot.
    pub(crate) fn describe(&self, names: &[&str]) -> String {
        const SIDES: [&str; 6] = ["down", "up", "north", "south", "west", "east"];
        const LOOKS: [&str; 8] = [
            "nothing",
            "faces",
            "outline: no jar",
            "outline: no shape in the jar",
            "outline: not in the jar",
            "outline: unreadable",
            "outline: over a bound",
            "outline: no name",
        ];
        const TINTS: [&str; 6] = [
            "",
            " grass",
            " leaves",
            " water",
            " redstone",
            " dry leaves",
        ];
        const BLENDS: [&str; 3] = ["opaque", "cut out", "translucent"];
        assert_eq!(names.len(), self.states.len());
        let mut text = format!(
            "water {} lava {}\ncolours {:02x?}\n",
            self.water, self.lava, self.colours
        );
        for (number, (name, state)) in names.iter().zip(&self.states).enumerate() {
            let hides: Vec<_> = (0..6)
                .filter(|side| state.hides >> side & 1 == 1)
                .map(|side| SIDES[side])
                .collect();
            writeln!(
                text,
                "{name}: {}, colour {:02x?}, hides {hides:?}, see-through {}, fluid {:?}, group {}, from face {}",
                LOOKS[usize::from(state.look)], state.colour, state.see_through, state.fluid, state.group, state.first
            )
            .unwrap();
            for face in self.faces_of(number) {
                let cull = SIDES
                    .get(usize::from(face.cull))
                    .copied()
                    .unwrap_or("nothing");
                writeln!(
                    text,
                    "  {:?} at {:?}, picture {} {}{}, lit {}, hidden by {cull}{}",
                    face.corners,
                    face.places,
                    face.picture,
                    BLENDS[usize::from(face.blend)],
                    TINTS[usize::from(face.tint)],
                    SIDES[usize::from(face.shade)],
                    ["", ", plain"][usize::from(face.plain)],
                )
                .unwrap();
            }
        }
        for (number, picture) in self.pictures.iter().enumerate() {
            writeln!(
                text,
                "picture {number}: {:?} then {:?}, the last {:?}",
                picture[0], picture[1], picture[255]
            )
            .unwrap();
        }
        text
    }
}

fn state(bytes: &[u8]) -> SeenState {
    SeenState {
        first: u32_at(bytes, 0),
        count: usize::from(u16_at(bytes, 4)),
        look: bytes[6],
        hides: bytes[7],
        colour: bytes[8..11].try_into().unwrap(),
        see_through: bytes[11],
        fluid: (bytes[12], bytes[13]),
        group: u16_at(bytes, 14),
    }
}

fn face(bytes: &[u8]) -> SeenFace {
    assert_eq!(bytes[47], 0);
    let number = |at: usize| i16_at(bytes, at * 2);
    SeenFace {
        corners: (0..4)
            .map(|c| [0, 1, 2].map(|axis| number(c * 3 + axis)))
            .collect(),
        places: (0..4)
            .map(|c| [0, 1].map(|axis| number(12 + c * 2 + axis)))
            .collect(),
        picture: u16_at(bytes, 40),
        shade: bytes[42],
        cull: bytes[43],
        tint: bytes[44],
        blend: bytes[45],
        plain: bytes[46],
    }
}
