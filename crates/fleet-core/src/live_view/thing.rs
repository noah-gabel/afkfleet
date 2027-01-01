//! What's in a picture beside its blocks: the bot, entities and block entities, each with an
//! open place for what a later release tells of it.

use super::area::whole;
use super::bytes::{Reader, Writer};
use super::caps::{MAX_DETAIL_BYTES, MAX_DETAILS, MAX_ENTITY_NAME};
use super::name::Code;
use super::{FormError, Part};
use crate::script::menu::ServerText;
use crate::script::{BlockPosition, Identifier, Position};

/// Why a [`Details`] took no more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DetailError {
    /// There are [`MAX_DETAILS`] entries already, or their bytes would pass
    /// [`MAX_DETAIL_BYTES`].
    #[error("an open place holds {max} entries of {bytes} bytes in all", max = MAX_DETAILS, bytes = MAX_DETAIL_BYTES)]
    Full,
    /// The tag isn't above the last one's.
    #[error("an open place's tags rise")]
    Order,
}

/// The open place of an entity or a block entity: entries of a tag and bytes, each with its
/// length in front, so that an app skips one whose tag it doesn't know (Plan.md P18.15 to
/// P18.19: a sign's text, a banner's pattern, equipment, a pose).
///
/// This release writes none. **Whoever adds one that holds a server's text cleans and bounds
/// it first,** as [`Entity::named`] does (security rule 7), and its reader holds it to the bound
/// and cleans it again itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Details(Vec<(u8, Vec<u8>)>);

impl Details {
    /// The place with an entry more. Tags rise, so each is there once.
    ///
    /// # Errors
    /// [`DetailError`] where it's full or `tag` isn't above the last one's.
    pub fn with(mut self, tag: u8, bytes: Vec<u8>) -> Result<Self, DetailError> {
        let held: usize = self.0.iter().map(|(_, bytes)| bytes.len()).sum();
        if self.0.len() == MAX_DETAILS || held + bytes.len() > MAX_DETAIL_BYTES {
            return Err(DetailError::Full);
        }
        if self.0.last().is_some_and(|(last, _)| *last >= tag) {
            return Err(DetailError::Order);
        }
        self.0.push((tag, bytes));
        Ok(self)
    }

    /// The bytes behind `tag`.
    #[must_use]
    pub fn get(&self, tag: u8) -> Option<&[u8]> {
        self.0
            .iter()
            .find(|(known, _)| *known == tag)
            .map(|(_, bytes)| bytes.as_slice())
    }

    fn put(&self, out: &mut Writer) {
        out.count(self.0.len());
        for (tag, bytes) in &self.0 {
            out.byte(*tag);
            out.count(bytes.len());
            out.bytes(bytes);
        }
    }

    fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let count = from.count(Part::Details, MAX_DETAILS, 2)?;
        let mut details = Self::default();
        for _ in 0..count {
            let tag = from.byte()?;
            let length = from.count(Part::Details, MAX_DETAIL_BYTES, 1)?;
            let bytes = from.take(length)?.to_vec();
            details = details
                .with(tag, bytes)
                .map_err(|_| FormError::NotAllowed {
                    part: Part::Details,
                })?;
        }
        Ok(details)
    }
}

/// An angle in 1/256 of a turn, as Minecraft itself sends an entity's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Angle(pub u8);

impl Angle {
    /// The angle of `degrees`, whatever turn they're in; 0 for no number.
    #[must_use]
    pub fn from_degrees(degrees: f32) -> Self {
        let turns = f64::from(degrees) / 360.0;
        let [part, ..] = whole(turns.rem_euclid(1.0) * 256.0).to_le_bytes();
        Self(part)
    }
}

/// Where an entity is and where it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    /// Its feet, in 1/64 of a block: x, y, z. A place more than 33 million blocks out is told at
    /// that distance; no Minecraft world reaches it.
    pub at: [i32; 3],
    /// Where its body is turned.
    pub body: Angle,
    /// Where its head is turned. A reader that doesn't know it takes the body's.
    pub head: Angle,
    /// How far it looks up (negative) or down.
    pub pitch: Angle,
}

impl Spot {
    /// The parts of a block a place is told in: 1.6 cm, which no eye sees while the app glides
    /// between two places.
    pub const PARTS: i32 = 64;

    /// An entity standing at `position`, its head turned as its body is.
    #[must_use]
    pub fn new(position: Position, body: Angle, pitch: Angle) -> Self {
        let parts = |value: f64| whole(value * f64::from(Self::PARTS));
        Self {
            at: [
                parts(position.x()),
                parts(position.y()),
                parts(position.z()),
            ],
            body,
            head: body,
            pitch,
        }
    }

    /// The square of the distance to `position`, in blocks.
    pub(super) fn square_to(&self, position: Position) -> f64 {
        let [x, y, z] = self
            .at
            .map(|parts| f64::from(parts) / f64::from(Self::PARTS));
        square(x, y, z, position)
    }

    fn put(&self, out: &mut Writer) {
        for part in self.at {
            out.signed(part);
        }
        out.bytes(&[self.body.0, self.head.0, self.pitch.0]);
    }

    fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let at = [from.signed()?, from.signed()?, from.signed()?];
        let [body, head, pitch] = from.array::<3>()?.map(Angle);
        Ok(Self {
            at,
            body,
            head,
            pitch,
        })
    }
}

/// The square of the distance from x, y, z to `position`.
fn square(x: f64, y: f64, z: f64, position: Position) -> f64 {
    let (x, y, z) = (x - position.x(), y - position.y(), z - position.z());
    x * x + y * y + z * z
}

/// An entity: a mob, a player, an item on the ground. `K` is its kind: as a reader of the world
/// names it, or as the [`Code`] that travels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity<K = Identifier> {
    id: i32,
    kind: K,
    name: ServerText,
    size: [u16; 2],
    spot: Spot,
    details: Details,
}

impl Entity {
    /// An entity Minecraft numbers `id`, of this kind, `width` and `height` blocks large.
    #[must_use]
    pub fn new(id: i32, kind: Identifier, [width, height]: [f32; 2], spot: Spot) -> Self {
        Self {
            id,
            kind,
            name: ServerText::default(),
            size: [Self::parts(width), Self::parts(height)],
            spot,
            details: Details::default(),
        }
    }

    /// A width or a height in the parts it travels in.
    pub(super) fn parts(blocks: f32) -> u16 {
        let parts = whole(f64::from(blocks) * f64::from(Spot::PARTS));
        u16::try_from(parts.max(0)).unwrap_or(u16::MAX)
    }

    /// The entity with the name a server gave it, cleaned and cut at [`MAX_ENTITY_NAME`]
    /// characters. A name of which nothing is left is none.
    #[must_use]
    pub fn named(mut self, raw: &str) -> Self {
        self.name = ServerText::clean(raw, MAX_ENTITY_NAME);
        self
    }

    /// The entity with its open place.
    #[must_use]
    pub fn with_details(mut self, details: Details) -> Self {
        self.details = details;
        self
    }

    /// The entity as it travels.
    pub(super) fn coded(&self, kind: Code) -> Entity<Code> {
        Entity {
            id: self.id,
            kind,
            name: self.name.clone(),
            size: self.size,
            spot: self.spot,
            details: self.details.clone(),
        }
    }
}

impl<K> Entity<K> {
    /// Minecraft's number of it, in this session.
    #[must_use]
    pub const fn id(&self) -> i32 {
        self.id
    }

    /// What it is.
    #[must_use]
    pub const fn kind(&self) -> &K {
        &self.kind
    }

    /// Its name, if it has one: a server's text, one line of plain text to be shown as text.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        (!self.name.is_empty()).then(|| self.name.as_str())
    }

    /// Its width and its height, in 1/64 of a block.
    #[must_use]
    pub const fn size(&self) -> [u16; 2] {
        self.size
    }

    /// Where it is.
    #[must_use]
    pub const fn spot(&self) -> Spot {
        self.spot
    }

    /// Its open place.
    #[must_use]
    pub const fn details(&self) -> &Details {
        &self.details
    }

    /// Moves it.
    pub(super) const fn move_to(&mut self, spot: Spot) {
        self.spot = spot;
    }
}

impl<K: PartialEq> Entity<K> {
    /// Whether nothing but the place differs from `other`.
    pub(super) fn only_moved_from(&self, other: &Self) -> bool {
        self.id == other.id
            && self.kind == other.kind
            && self.name == other.name
            && self.size == other.size
            && self.details == other.details
    }
}

impl Entity<Code> {
    pub(super) fn put(&self, out: &mut Writer) {
        out.signed(self.id);
        self.kind.put(out);
        out.text(self.name.as_str());
        for part in self.size {
            out.var(u32::from(part));
        }
        self.spot.put(out);
        self.details.put(out);
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let (id, kind) = (from.signed()?, Code::read(from)?);
        let text = from.text(Part::Text, 4 * MAX_ENTITY_NAME)?;
        if text.chars().count() > MAX_ENTITY_NAME {
            return Err(FormError::NotAllowed { part: Part::Text });
        }
        Ok(Self {
            id,
            kind,
            // Whoever wrote it cleaned it, by the rules of its own release or by none.
            name: ServerText::clean(text, MAX_ENTITY_NAME),
            size: [from.short()?, from.short()?],
            spot: Spot::read(from)?,
            details: Details::read(from)?,
        })
    }
}

/// An entity that did nothing but move: its number, and where it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moved {
    /// Minecraft's number of it.
    pub id: i32,
    /// Where it is.
    pub spot: Spot,
}

impl Moved {
    pub(super) fn put(&self, out: &mut Writer) {
        out.signed(self.id);
        self.spot.put(out);
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        Ok(Self {
            id: from.signed()?,
            spot: Spot::read(from)?,
        })
    }
}

/// A block entity: what a chest, a sign or a banner is beside its block's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEntity<K = Identifier> {
    /// Its block.
    pub at: BlockPosition,
    /// What it is.
    pub kind: K,
    /// Its open place.
    pub details: Details,
}

impl BlockEntity {
    /// The block entity as it travels.
    pub(super) fn coded(&self, kind: Code) -> BlockEntity<Code> {
        BlockEntity {
            at: self.at,
            kind,
            details: self.details.clone(),
        }
    }

    /// The square of the distance to `position`, in blocks.
    pub(super) fn square_to(&self, position: Position) -> f64 {
        Self::square(self.at, position)
    }

    /// The same for one that would be at the block `at`.
    pub(super) fn square(at: BlockPosition, position: Position) -> f64 {
        let BlockPosition { x, y, z } = at;
        square(f64::from(x), f64::from(y), f64::from(z), position)
    }
}

impl BlockEntity<Code> {
    pub(super) fn put(&self, out: &mut Writer) {
        put_block(self.at, out);
        self.kind.put(out);
        self.details.put(out);
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        Ok(Self {
            at: read_block(from)?,
            kind: Code::read(from)?,
            details: Details::read(from)?,
        })
    }
}

pub(super) fn put_block(at: BlockPosition, out: &mut Writer) {
    out.signed(at.x);
    out.signed(at.y);
    out.signed(at.z);
}

pub(super) fn read_block(from: &mut Reader<'_>) -> Result<BlockPosition, FormError> {
    Ok(BlockPosition {
        x: from.signed()?,
        y: from.signed()?,
        z: from.signed()?,
    })
}

/// The bot itself, for the camera: exact, where an entity's place is rounded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bot {
    id: i32,
    position: Position,
    look: [f32; 2],
}

impl Bot {
    /// A bot at `position`, looking along `yaw` and `pitch` in degrees. `id` is Minecraft's
    /// number of it: a [`Scene`](super::Scene) lists the bot among the entities too, as the
    /// player it is, and by the number the app knows which one that is. `None` for an angle
    /// that's no number.
    #[must_use]
    pub fn new(id: i32, position: Position, yaw: f32, pitch: f32) -> Option<Self> {
        (yaw.is_finite() && pitch.is_finite()).then_some(Self {
            id,
            position,
            look: [yaw, pitch],
        })
    }

    /// Minecraft's number of it.
    #[must_use]
    pub const fn id(&self) -> i32 {
        self.id
    }

    /// Where its feet are.
    #[must_use]
    pub const fn position(&self) -> Position {
        self.position
    }

    /// Where it looks, in degrees: left and right, then up (negative) and down.
    #[must_use]
    pub const fn look(&self) -> [f32; 2] {
        self.look
    }

    pub(super) fn put(&self, out: &mut Writer) {
        out.signed(self.id);
        for part in [self.position.x(), self.position.y(), self.position.z()] {
            out.bytes(&part.to_le_bytes());
        }
        for part in self.look {
            out.bytes(&part.to_le_bytes());
        }
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Result<Self, FormError> {
        let refused = FormError::NotAllowed {
            part: Part::Position,
        };
        let id = from.signed()?;
        let mut decimal = || from.array().map(f64::from_le_bytes);
        let position =
            Position::try_new(decimal()?, decimal()?, decimal()?).map_err(|_| refused)?;
        let mut angle = || from.array().map(f32::from_le_bytes);
        Self::new(id, position, angle()?, angle()?).ok_or(refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn spot(x: f64) -> Spot {
        Spot::new(
            Position::try_new(x, 64.5, -0.01).unwrap(),
            Angle::from_degrees(90.0),
            Angle::from_degrees(-45.0),
        )
    }

    fn cow() -> Entity {
        Entity::new(7, "cow".parse().unwrap(), [0.9, 1.4], spot(1.0))
    }

    #[rstest]
    #[case::north(0.0, 0)]
    #[case::a_quarter(90.0, 64)]
    #[case::the_other_way(-90.0, 192)]
    #[case::many_turns(3690.0, 64)]
    #[case::almost_a_turn(359.99, 255)]
    #[case::hardly_below_zero(-1e-12, 255)]
    #[case::nearer_to_zero_than_a_turn_can_tell(-1e-30, 0)]
    #[case::no_number(f32::NAN, 0)]
    #[case::endless(f32::INFINITY, 0)]
    fn an_angle_is_a_part_of_a_turn(#[case] degrees: f32, #[case] expected: u8) {
        assert_eq!(Angle::from_degrees(degrees), Angle(expected));
    }

    #[test]
    fn a_place_is_told_in_parts_of_a_block() {
        assert_eq!(spot(1.0).at, [64, 4128, -1]);
        assert_eq!(spot(1e300).at, [i32::MAX, 4128, -1]);
        assert_eq!(spot(-0.5).at, [-32, 4128, -1]);
        assert_eq!(cow().size(), [57, 89]);
        let odd = Entity::new(1, "cow".parse().unwrap(), [-1.0, 1e9], spot(0.0));
        assert_eq!(odd.size(), [0, u16::MAX]);
    }

    /// A name is a server's text: no codes, no controls, no hidden or turned characters, and
    /// never longer than its bound.
    #[rstest]
    #[case::plain("AfkBot1", Some("AfkBot1"))]
    #[case::codes("\u{a7}cBig \u{a7}lCow", Some("Big Cow"))]
    #[case::a_line_break("a\nb", Some("ab"))]
    #[case::turned_around("\u{202e}abc", Some("abc"))]
    #[case::nothing_left("\u{a7}c\u{200b}", None)]
    fn a_name_is_cleaned(#[case] raw: &str, #[case] expected: Option<&str>) {
        assert_eq!(cow().named(raw).name(), expected);
    }

    #[test]
    fn a_name_is_cut_at_its_bound() {
        let long = cow().named(&"\u{1f404}".repeat(MAX_ENTITY_NAME + 1));

        assert_eq!(
            long.name(),
            Some("\u{1f404}".repeat(MAX_ENTITY_NAME).as_str())
        );
    }

    /// An entity called `text`, as a release with other rules might write it.
    fn read_named(text: &str) -> Result<Entity<Code>, FormError> {
        let mut out = Writer::default();
        out.signed(7);
        Code::from(2).put(&mut out);
        out.text(text);
        out.var(1);
        out.var(1);
        spot(0.0).put(&mut out);
        Details::default().put(&mut out);
        Entity::read(&mut Reader::new(&out.into_bytes()))
    }

    /// Which characters are cleaned away can change from release to release, and a server picks
    /// the name: refused, one such mob would keep an app from every picture.
    #[rstest]
    #[case::clean("Cow", Some("Cow"))]
    #[case::a_code("\u{a7}cCow", Some("Cow"))]
    #[case::hidden("Co\u{200b}w", Some("Cow"))]
    #[case::nothing_left("\u{a7}c\u{202e}", None)]
    fn a_name_is_cleaned_again_by_its_reader(#[case] text: &str, #[case] name: Option<&str>) {
        assert_eq!(read_named(text).unwrap().name(), name);
    }

    #[rstest]
    #[case::in_characters(&"a".repeat(MAX_ENTITY_NAME + 1))]
    #[case::in_characters_that_would_be_cleaned_away(&"\u{200b}".repeat(MAX_ENTITY_NAME + 1))]
    fn a_name_past_its_bound_is_refused(#[case] text: &str) {
        let refused = FormError::NotAllowed { part: Part::Text };
        assert_eq!(read_named(text), Err(refused));
    }

    #[test]
    fn an_open_place_has_a_bound_and_each_tag_once() {
        let full = Details::default()
            .with(3, vec![0; MAX_DETAIL_BYTES])
            .unwrap();

        assert_eq!(full.get(3).map(<[u8]>::len), Some(MAX_DETAIL_BYTES));
        assert_eq!(full.get(4), None);
        assert_eq!(full.clone().with(4, vec![0]), Err(DetailError::Full));
        assert_eq!(full.with(3, Vec::new()), Err(DetailError::Order));
        let mut many = Details::default();
        for tag in 0..u8::try_from(MAX_DETAILS).unwrap() {
            many = many.with(tag, Vec::new()).unwrap();
        }
        assert_eq!(many.with(99, Vec::new()), Err(DetailError::Full));
    }

    #[rstest]
    #[case::turned(f32::NAN, 0.0)]
    #[case::raised(0.0, f32::INFINITY)]
    fn a_bot_that_looks_nowhere_is_none(#[case] yaw: f32, #[case] pitch: f32) {
        let position = Position::try_new(0.0, 0.0, 0.0).unwrap();
        assert_eq!(Bot::new(1, position, yaw, pitch), None);
    }
}
