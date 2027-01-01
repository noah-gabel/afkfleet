//! What a code in a picture stands for: a block state or a kind of thing by its name, and a
//! block's outline as boxes.

use super::area::whole;
use super::bytes::{Reader, Writer};
use super::caps::{MAX_BOXES, MAX_NAME};
use super::{FormError, Part};
use crate::script::Identifier;

/// What a block, an entity's kind or a block entity's kind is written as: one of the three marks,
/// or a name's number in this picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Code(u16);

impl Code {
    /// What's here isn't known: never the same as air.
    pub const MISSING: Self = Self(0);
    /// Air of any kind: nothing to draw.
    pub const AIR: Self = Self(1);
    /// A block that no open side shows, neither to the bot nor to the sky. What's there isn't
    /// told, and that it may be air isn't either.
    pub const HIDDEN: Self = Self(2);
    /// The first name's code.
    const FIRST: u16 = 3;

    /// The code of the picture's name number `index`, counted from 0. `None` past what two bytes
    /// hold.
    #[must_use]
    pub(super) fn of_name(index: usize) -> Option<Self> {
        u16::try_from(index)
            .ok()?
            .checked_add(Self::FIRST)
            .map(Self)
    }

    /// Which name it is, counted from 0 in the order the picture told them; `None` for a mark.
    #[must_use]
    pub fn name(self) -> Option<usize> {
        self.0.checked_sub(Self::FIRST).map(usize::from)
    }

    pub(super) const fn get(self) -> u16 {
        self.0
    }

    pub(super) fn put(self, out: &mut Writer) {
        out.var(u32::from(self.0));
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        from.short().map(Self)
    }
}

impl From<u16> for Code {
    fn from(code: u16) -> Self {
        Self(code)
    }
}

/// One box of a block's outline, in 1/32 of a block from the block's own corner. A box may reach
/// out of its block, as a piston's arm does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OutlineBox {
    /// Its lowest corner: x, y, z.
    pub from: [i8; 3],
    /// Its highest corner.
    pub to: [i8; 3],
}

impl OutlineBox {
    /// The parts of a block a corner is told in: vanilla's shapes are made of 1/16 and their
    /// halves.
    pub const PARTS: i8 = 32;

    /// The box between two corners, in blocks, rounded outwards so that a thin one keeps a
    /// thickness. A corner more than about four blocks away is moved there. `None` where a
    /// corner is no number.
    #[must_use]
    pub fn between(one: [f64; 3], other: [f64; 3]) -> Option<Self> {
        let parts = |value: f64| value * f64::from(Self::PARTS);
        let short = |value: i32| {
            let nearest = value.clamp(i32::from(i8::MIN), i32::from(i8::MAX));
            i8::try_from(nearest).unwrap_or(0)
        };
        if one.iter().chain(&other).any(|value| value.is_nan()) {
            return None;
        }
        let [ax, ay, az] = one;
        let [bx, by, bz] = other;
        let low = |a: f64, b: f64| short(whole(parts(a.min(b))));
        // The whole number at or above a value is the negative of the one below its negative.
        let high = |a: f64, b: f64| short(whole(-parts(a.max(b))).saturating_neg());
        Some(Self {
            from: [low(ax, bx), low(ay, by), low(az, bz)],
            to: [high(ax, bx), high(ay, by), high(az, bz)],
        })
    }

    /// The box around this one and `other`.
    fn around(self, other: Self) -> Self {
        let [ax, ay, az] = self.from;
        let [bx, by, bz] = other.from;
        let [cx, cy, cz] = self.to;
        let [dx, dy, dz] = other.to;
        Self {
            from: [ax.min(bx), ay.min(by), az.min(bz)],
            to: [cx.max(dx), cy.max(dy), cz.max(dz)],
        }
    }
}

/// Why a text is no [`Name`]. It never holds the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a name is 1 to {max} characters of a block state's writing", max = MAX_NAME)]
pub struct NameError;

/// A name of a picture: a block state as vanilla writes it, with its properties in the
/// alphabet's order (`minecraft:oak_stairs[facing=east,half=top]`), and its outline; or a kind
/// of entity or block entity (`minecraft:cow`), which has none.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Name {
    /// Empty only for [`Name::unknown`].
    text: String,
    outline: Vec<OutlineBox>,
}

impl Name {
    /// A block state called `text` with `outline`. An outline of more than [`MAX_BOXES`] boxes
    /// becomes the one around them.
    ///
    /// # Errors
    /// [`NameError`] for a text that's empty, longer than [`MAX_NAME`] or holds a character no
    /// state's name has.
    pub fn of_state(
        text: &str,
        outline: impl IntoIterator<Item = OutlineBox>,
    ) -> Result<Self, NameError> {
        if text.is_empty() || !is_name(text) {
            return Err(NameError);
        }
        let mut boxes = outline.into_iter();
        let mut outline: Vec<OutlineBox> = boxes.by_ref().take(MAX_BOXES).collect();
        if let Some(more) = boxes.next() {
            let around = outline
                .into_iter()
                .chain(boxes)
                .fold(more, OutlineBox::around);
            outline = vec![around];
        }
        Ok(Self {
            text: text.to_owned(),
            outline,
        })
    }

    /// A kind of entity or block entity.
    #[must_use]
    pub(super) fn of_kind(kind: &Identifier) -> Self {
        Self {
            text: kind.as_str().to_owned(),
            outline: Vec::new(),
        }
    }

    /// The name of a state that has none: whoever reads its code shows the block as missing.
    #[must_use]
    pub(super) const fn unknown() -> Self {
        Self {
            text: String::new(),
            outline: Vec::new(),
        }
    }

    /// Whether it's a state nobody could name.
    pub(super) const fn is_unknown(&self) -> bool {
        self.text.is_empty()
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// A block's outline: no box where there's none to draw, or none is known.
    #[must_use]
    pub fn outline(&self) -> &[OutlineBox] {
        &self.outline
    }

    pub(super) fn put(&self, out: &mut Writer) {
        out.text(&self.text);
        out.count(self.outline.len());
        for one in &self.outline {
            for corner in one.from.into_iter().chain(one.to) {
                out.byte(corner.cast_unsigned());
            }
        }
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let text = from.text(Part::Name, MAX_NAME)?;
        let outline = from.list(Part::OutlineBox, MAX_BOXES, 6, |from| {
            let [ax, ay, az, bx, by, bz] = from.array::<6>()?.map(u8::cast_signed);
            let ordered = ax <= bx && ay <= by && az <= bz;
            ordered
                .then_some(OutlineBox {
                    from: [ax, ay, az],
                    to: [bx, by, bz],
                })
                .ok_or(FormError::NotAllowed {
                    part: Part::OutlineBox,
                })
        })?;
        // A later release may write names with other characters: this one can't draw those, and
        // goes on with the picture.
        if !is_name(text) {
            return Ok(Self::unknown());
        }
        Ok(Self {
            text: text.to_owned(),
            outline,
        })
    }
}

/// Whether `text` is short enough and has only the characters of an identifier and of the
/// properties behind it.
fn is_name(text: &str) -> bool {
    let allowed = |byte: u8| {
        byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(
                byte,
                b'_' | b'-' | b'.' | b'/' | b':' | b'[' | b']' | b'=' | b','
            )
    };
    text.len() <= MAX_NAME && text.bytes().all(allowed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    const CUBE: OutlineBox = OutlineBox {
        from: [0; 3],
        to: [32; 3],
    };

    #[test]
    fn the_three_marks_are_no_names() {
        let marks = [Code::MISSING, Code::AIR, Code::HIDDEN];
        assert_eq!(marks.map(Code::get), [0, 1, 2]);
        assert_eq!(marks.map(Code::name), [None; 3]);
        let first = Code::of_name(0).unwrap();
        assert_eq!((first.get(), first.name()), (3, Some(0)));
        assert_eq!(Code::of_name(65_532).map(Code::get), Some(65_535));
        assert_eq!(Code::of_name(65_533), None);
    }

    #[rstest]
    #[case::a_whole_block([0.0; 3], [1.0; 3], CUBE)]
    #[case::corners_in_any_order([1.0; 3], [0.0; 3], CUBE)]
    #[case::a_chain([6.5 / 16.0, 0.0, 6.5 / 16.0], [9.5 / 16.0, 1.0, 9.5 / 16.0],
        OutlineBox { from: [13, 0, 13], to: [19, 32, 19] })]
    #[case::out_of_its_block([0.0, -0.25, 0.0], [1.0, 1.5, 1.0],
        OutlineBox { from: [0, -8, 0], to: [32, 48, 32] })]
    #[case::a_thin_one_keeps_a_thickness([0.0, 0.01, 0.0], [1.0, 0.02, 1.0],
        OutlineBox { from: [0, 0, 0], to: [32, 1, 32] })]
    #[case::far_out([-1e9, 0.0, 0.0], [f64::INFINITY, 1.0, 1.0],
        OutlineBox { from: [-128, 0, 0], to: [127, 32, 32] })]
    fn a_box_is_told_in_parts_of_a_block(
        #[case] one: [f64; 3],
        #[case] other: [f64; 3],
        #[case] expected: OutlineBox,
    ) {
        assert_eq!(OutlineBox::between(one, other), Some(expected));
    }

    #[test]
    fn a_box_with_a_corner_that_is_no_number_is_none() {
        assert_eq!(OutlineBox::between([0.0; 3], [1.0, f64::NAN, 1.0]), None);
    }

    #[rstest]
    #[case::a_block("minecraft:stone", true)]
    #[case::with_properties("minecraft:oak_stairs[facing=east,half=top]", true)]
    #[case::the_longest(&"a".repeat(MAX_NAME), true)]
    #[case::empty("", false)]
    #[case::too_long(&"a".repeat(MAX_NAME + 1), false)]
    #[case::a_space("minecraft:oak stairs", false)]
    #[case::upper_case("minecraft:Stone", false)]
    #[case::markup("<b>", false)]
    fn a_states_name_has_a_states_characters(#[case] text: &str, #[case] allowed: bool) {
        assert_eq!(Name::of_state(text, []).is_ok(), allowed);
    }

    #[test]
    fn an_outline_of_too_many_boxes_is_the_one_around_them() {
        let one = |at: i8| OutlineBox {
            from: [at, 0, at],
            to: [at + 1, 32, at + 2],
        };
        let boxes = i8::try_from(MAX_BOXES).unwrap();

        let fits = Name::of_state("a", (0..boxes).map(one)).unwrap();
        let too_many = Name::of_state("a", (0..=boxes).map(one)).unwrap();

        assert_eq!(fits.outline().len(), MAX_BOXES);
        assert_eq!(
            too_many.outline(),
            [OutlineBox {
                from: [0, 0, 0],
                to: [17, 32, 18]
            }]
        );
    }

    proptest! {
        /// Rounded outwards: a box never loses a part of the block's outline.
        #[test]
        fn a_box_holds_what_it_was_made_of(
            one in prop::array::uniform3(-3.9..3.9_f64),
            other in prop::array::uniform3(-3.9..3.9_f64),
        ) {
            let made = OutlineBox::between(one, other).unwrap();
            for axis in 0..3 {
                let (low, high) = (one[axis].min(other[axis]), one[axis].max(other[axis]));
                prop_assert!(f64::from(made.from[axis]) <= low * 32.0);
                prop_assert!(f64::from(made.to[axis]) >= high * 32.0);
                prop_assert!(low * 32.0 - f64::from(made.from[axis]) < 1.0);
                prop_assert!(f64::from(made.to[axis]) - high * 32.0 < 1.0);
            }
        }
    }
}
