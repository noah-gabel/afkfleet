//! From a model's boxes to the faces that are drawn: turned, with every
//! corner's place in the texture, in whole numbers.
//!
//! The numbers are made whole here, in 1/1024 of a block, so that a pack is
//! the same bytes on every PC: how a sine is rounded in its last place
//! isn't, and it's gone after this.

use crate::limits::Limits;
use crate::model::{Chain, Element, Face as Written, Rotation};
use crate::picture::Blend;
use crate::side::{Side, Turn};
use crate::zip::Fault;

/// A block's width, and a picture's, in the numbers of a [`Face`].
pub(crate) const BLOCK: i16 = 1_024;
/// How far a corner may lie from its block's edge: four blocks.
const FAR: f64 = 4_096.0;
/// Where a model's boxes may begin and end, in sixteenths of a block, and
/// where a face's part of its texture may.
const BOX: std::ops::RangeInclusive<f64> = -16.0..=32.0;

/// A face as it's drawn: four corners, counterclockwise as one looks at it
/// from outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Face {
    pub(crate) corners: [[i16; 3]; 4],
    /// Each corner's place in the picture: to the right, then down.
    pub(crate) places: [[i16; 2]; 4],
    pub(crate) picture: u16,
    pub(crate) blend: Blend,
    /// The side it's lit like.
    pub(crate) shade: Side,
    /// The neighbour that hides it.
    pub(crate) cull: Option<Side>,
    /// Whether the block's tint colours it.
    pub(crate) tinted: bool,
}

/// Turns a model into faces. `picture` gives a texture's picture its number
/// in the pack.
pub(crate) fn bake(
    chain: &Chain,
    turn: Turn,
    lock: bool,
    limits: &Limits,
    mut picture: impl FnMut(&str) -> Result<(u16, Blend), Fault>,
) -> Result<Vec<Face>, Fault> {
    let mut faces = Vec::with_capacity(chain.faces());
    for element in chain.elements() {
        let reach = element.from.iter().chain(&element.to);
        if !reach.into_iter().all(|at| BOX.contains(at)) {
            return Err(Fault::Unreadable);
        }
        for (side, face) in element.faces.iter() {
            let shape = Shape::of(element, side, face, turn, lock).ok_or(Fault::Unreadable)?;
            // A face without an area: nobody sees it.
            let Some(looks_to) = shape.looks_to() else {
                continue;
            };
            let (name, translucent) = chain.picture(&face.texture, limits)?;
            let (number, blend) = picture(name)?;
            faces.push(Face {
                corners: shape.corners,
                places: shape.places,
                picture: number,
                blend: if translucent {
                    Blend::Translucent
                } else {
                    blend
                },
                shade: element.shade.unwrap_or(looks_to),
                cull: face.cullface.map(|side| turn.side(side)),
                tinted: face.is_tinted(),
            });
        }
    }
    Ok(faces)
}

/// A face's corners and their places in its texture.
struct Shape {
    corners: [[i16; 3]; 4],
    places: [[i16; 2]; 4],
}

impl Shape {
    /// `None` if the model asks for what this can't draw.
    fn of(element: &Element, side: Side, face: &Written, turn: Turn, lock: bool) -> Option<Self> {
        let corners = corners(side, element.from, element.to);
        let mut places = places(side, corners, face)?;
        if lock {
            // The texture lies as it would on the side the face goes to: the point of the
            // block that shows a place of the texture is turned along with the block, and
            // shows what lies there.
            places =
                places.map(|place| place_of(turn.side(side), turn.point(point_of(side, place))));
        }
        let corners = match &element.rotation {
            Some(rotation) => rotated(corners, rotation)?,
            None => corners,
        };
        Some(Self {
            corners: whole(corners.map(|corner| turn.point(corner)))?,
            places: whole(places)?,
        })
    }

    /// The side it looks to, `None` if it has no area.
    fn looks_to(&self) -> Option<Side> {
        Side::nearest(self.normal())
    }

    fn normal(&self) -> [i64; 3] {
        normal(&self.corners)
    }
}

/// The direction the corners' face looks to, as long as its area is large.
fn normal(corners: &[[i16; 3]; 4]) -> [i64; 3] {
    let [first, second, _, last] = corners.map(|corner| corner.map(i64::from));
    let step = |to: [i64; 3]| {
        let ([x, y, z], [from_x, from_y, from_z]) = (to, first);
        [x - from_x, y - from_y, z - from_z]
    };
    let (down, right) = (step(second), step(last));
    let cross = |[ax, ay, az]: [i64; 3], [bx, by, bz]: [i64; 3]| {
        [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
    };
    cross(down, right)
}

impl Face {
    /// The side of the block this face covers whole, if it does.
    pub(crate) fn covers(&self) -> Option<Side> {
        let side = Side::nearest(normal(&self.corners))?;
        // The four corners of that side, each hit by one of the face's: at the side's edge
        // of the block, and at or beyond the block's four other edges.
        let mut hit = [false; 4];
        for corner in self.corners {
            let ([x, y, z], [dx, dy, dz]) = (corner, side.step());
            let (step, depth, across, along) = match side {
                Side::Down | Side::Up => (dy, y, x, z),
                Side::North | Side::South => (dz, z, x, y),
                Side::West | Side::East => (dx, x, z, y),
            };
            if depth != if step < 0 { 0 } else { BLOCK } {
                return None;
            }
            let place = match (across <= 0, across >= BLOCK, along <= 0, along >= BLOCK) {
                (true, _, true, _) => 0,
                (true, _, _, true) => 1,
                (_, true, true, _) => 2,
                (_, true, _, true) => 3,
                _ => return None,
            };
            if let Some(hit) = hit.get_mut(place) {
                *hit = true;
            }
        }
        hit.iter().all(|hit| *hit).then_some(side)
    }

    /// Whether this face is a side of its block and nothing else: the whole
    /// side, hidden by that neighbour and lit like it, with its texture
    /// upright. Such faces of neighbouring blocks may be drawn as one.
    pub(crate) fn is_plain(&self) -> bool {
        let Some(side) = self.covers() else {
            return false;
        };
        let upright = |(corner, place): (&[i16; 3], &[i16; 2])| {
            let expected = place_of(side, corner.map(|at| f64::from(at) / UNIT));
            whole([expected]) == Some([*place])
        };
        self.cull == Some(side)
            && self.shade == side
            && self.corners.iter().zip(&self.places).all(upright)
    }
}

/// The corners of a box's side, counterclockwise from outside, beginning at
/// its texture's upper left.
fn corners(side: Side, [x0, y0, z0]: [f64; 3], [x1, y1, z1]: [f64; 3]) -> [[f64; 3]; 4] {
    match side {
        Side::Down => [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
        Side::Up => [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        Side::North => [[x1, y1, z0], [x1, y0, z0], [x0, y0, z0], [x0, y1, z0]],
        Side::South => [[x0, y1, z1], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1]],
        Side::West => [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
        Side::East => [[x1, y1, z1], [x1, y0, z1], [x1, y0, z0], [x1, y1, z0]],
    }
}

/// Where a point of the block lies in a texture that is upright on `side`.
fn place_of(side: Side, [x, y, z]: [f64; 3]) -> [f64; 2] {
    match side {
        Side::Down => [x, 16.0 - z],
        Side::Up => [x, z],
        Side::North => [16.0 - x, 16.0 - y],
        Side::South => [x, 16.0 - y],
        Side::West => [z, 16.0 - y],
        Side::East => [16.0 - z, 16.0 - y],
    }
}

/// A point of the block that lies at a place of the texture: [`place_of`]
/// the other way round. How deep it lies in the block says nothing there.
fn point_of(side: Side, [u, v]: [f64; 2]) -> [f64; 3] {
    match side {
        Side::Down => [u, 8.0, 16.0 - v],
        Side::Up => [u, 8.0, v],
        Side::North => [16.0 - u, 16.0 - v, 8.0],
        Side::South => [u, 16.0 - v, 8.0],
        Side::West => [8.0, 16.0 - v, u],
        Side::East => [8.0, 16.0 - v, 16.0 - u],
    }
}

/// The corners' places in the face's texture: the part it names, or the one
/// that lies where the face does, turned by quarters.
fn places(side: Side, corners: [[f64; 3]; 4], face: &Written) -> Option<[[f64; 2]; 4]> {
    let [first, _, third, _] = corners;
    let [left, top, right, bottom] = face.uv.unwrap_or_else(|| {
        let ([left, top], [right, bottom]) = (place_of(side, first), place_of(side, third));
        [left, top, right, bottom]
    });
    if ![left, top, right, bottom].iter().all(|at| BOX.contains(at)) {
        return None;
    }
    let [a, b, c, d] = [[left, top], [left, bottom], [right, bottom], [right, top]];
    match face.rotation {
        0 => Some([a, b, c, d]),
        90 => Some([b, c, d, a]),
        180 => Some([c, d, a, b]),
        270 => Some([d, a, b, c]),
        _ => None,
    }
}

/// Turns a box's corners as the model says, around one axis after the
/// other: counterclockwise as one looks along the axis at the origin.
fn rotated(corners: [[f64; 3]; 4], rotation: &Rotation) -> Option<[[f64; 3]; 4]> {
    let [ox, oy, oz] = rotation.origin;
    let [x, y, z] = rotation.angles().map(|angle| angle.to_radians().sin_cos());
    let stretch = |(sine, cosine): (f64, f64)| 1.0 / sine.abs().max(cosine.abs());
    let [sx, sy, sz] = match rotation.angles().map(|angle| angle != 0.0) {
        _ if !rotation.rescale => [1.0; 3],
        [_, false, false] => [1.0, stretch(x), stretch(x)],
        [false, _, false] => [stretch(y), 1.0, stretch(y)],
        [false, false, _] => [stretch(z), stretch(z), 1.0],
        // No block of 26.4.1 stretches a box that's turned around two axes.
        _ => return None,
    };
    Some(corners.map(|[px, py, pz]| {
        let (dx, dy, dz) = (px - ox, py - oy, pz - oz);
        let (dy, dz) = (dy * x.1 - dz * x.0, dy * x.0 + dz * x.1);
        let (dz, dx) = (dz * y.1 - dx * y.0, dz * y.0 + dx * y.1);
        let (dx, dy) = (dx * z.1 - dy * z.0, dx * z.0 + dy * z.1);
        [ox + dx * sx, oy + dy * sy, oz + dz * sz]
    }))
}

/// How many of a face's units a sixteenth of a block has.
const UNIT: f64 = 64.0;

/// Sixteenths of a block as whole numbers in the pack's unit, `None` if one
/// lies too far out.
fn whole<const N: usize, const M: usize>(values: [[f64; N]; M]) -> Option<[[i16; N]; M]> {
    let mut out = [[0; N]; M];
    for (out, values) in out.iter_mut().flatten().zip(values.iter().flatten()) {
        *out = rounded(value_in_units(*values))?;
    }
    Some(out)
}

fn value_in_units(sixteenths: f64) -> f64 {
    sixteenths * UNIT
}

/// The whole number nearest to `value`, of two the even one; `None` for one
/// further out than [`FAR`] (or no number).
fn rounded(value: f64) -> Option<i16> {
    // From 2^52 to 2^53 a number's last bit counts ones. So of a small number that's added
    // to one there, what's left is the whole number, in the lowest bits.
    const ONES: f64 = 6_755_399_441_055_744.0;
    if !value.is_finite() || value.abs() > FAR {
        return None;
    }
    let bits = (value + ONES).to_bits().wrapping_sub(ONES.to_bits());
    i16::try_from(bits.cast_signed()).ok()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;
    use crate::model::Model;

    const STILL: (i32, i32, i32) = (0, 0, 0);

    /// The faces of a model of these boxes, with every texture opaque.
    fn faces(elements: &str, turn: (i32, i32, i32), lock: bool) -> Result<Vec<Face>, Fault> {
        let json = format!(r#"{{"textures": {{"a": "block/a"}}, "elements": [{elements}]}}"#);
        let model = Model::read(json.as_bytes(), &Limits::SHIPPED, &mut { usize::MAX })?;
        let turn = Turn::of_degrees(turn.0, turn.1, turn.2).unwrap();
        bake(
            &Chain(vec![Rc::new(model)]),
            turn,
            lock,
            &Limits::SHIPPED,
            |_| Ok((0, Blend::Opaque)),
        )
    }

    /// A box with one face on each side named.
    fn cube(from: [i32; 3], to: [i32; 3], sides: &[&str], more: &str) -> String {
        let faces: Vec<_> = sides
            .iter()
            .map(|side| format!(r##""{side}": {{"texture": "#a", "cullface": "{side}"}}"##))
            .collect();
        format!(
            r#"{{"from": {from:?}, "to": {to:?}, "faces": {{{}}} {more}}}"#,
            faces.join(",")
        )
    }

    const SIDES: [&str; 6] = ["down", "up", "north", "south", "west", "east"];

    #[test]
    fn a_whole_cube_covers_and_is_plain_on_all_six_sides() {
        let faces = faces(&cube([0; 3], [16; 3], &SIDES, ""), STILL, false).unwrap();

        let covered: Vec<_> = faces.iter().filter_map(Face::covers).collect();
        assert_eq!(covered, Side::ALL);
        assert!(faces.iter().all(Face::is_plain));
        for (face, side) in faces.iter().zip(Side::ALL) {
            assert_eq!((face.shade, face.cull), (side, Some(side)));
            // Counterclockwise from outside: the normal looks out of the block.
            assert_eq!(normal(&face.corners).map(i64::signum), side.step());
        }
    }

    #[test]
    fn a_slab_covers_only_its_bottom() {
        let faces = faces(&cube([0; 3], [16, 8, 16], &SIDES, ""), STILL, false).unwrap();

        let covered: Vec<_> = faces.iter().filter_map(Face::covers).collect();
        assert_eq!(covered, [Side::Down]);
    }

    #[test]
    fn a_face_inside_the_block_covers_no_side() {
        let faces = faces(&cube([0, 0, 0], [16, 15, 16], &["up"], ""), STILL, false).unwrap();

        assert_eq!(faces[0].covers(), None);
    }

    #[test]
    fn a_turned_block_shows_its_front_where_it_faces() {
        // A face on the north side of the model, turned as "facing=east" is.
        let faces = faces(
            &cube([0; 3], [16, 8, 16], &["north"], ""),
            (0, 90, 0),
            false,
        )
        .unwrap();

        let face = &faces[0];
        assert_eq!((face.shade, face.cull), (Side::East, Some(Side::East)));
        assert!(face.corners.iter().all(|[x, ..]| *x == BLOCK));
        // Its texture turned with it: the upper left is still where one sees it so.
        assert_eq!(face.corners[0], [1024, 512, 1024]);
        assert_eq!(face.places[0], [0, 512]);
    }

    #[test]
    fn a_locked_texture_stays_as_the_world_lies() {
        // The half of a stair's top that its model has in the east.
        let half = cube([8, 0, 0], [16, 16, 16], &["up"], "");
        let turned = faces(&half, (0, 90, 0), false).unwrap();
        let locked = faces(&half, (0, 90, 0), true).unwrap();

        // Both now lie in the south, on the same corners.
        assert_eq!(turned[0].corners, locked[0].corners);
        assert_eq!(turned[0].corners[0], [1024, 1024, 512]);
        // One shows its own right half, turned; the other the texture's lower half, upright.
        assert_eq!(turned[0].places[0], [512, 0]);
        assert_eq!(locked[0].places[0], [1024, 512]);
        for (corner, place) in locked[0].corners.iter().zip(&locked[0].places) {
            assert_eq!([corner[0], corner[2]], *place);
        }
    }

    #[test]
    fn a_locked_face_keeps_the_part_of_the_texture_it_names() {
        let face = r##"{"from": [0, 0, 0], "to": [16, 16, 16],
            "faces": {"up": {"texture": "#a", "uv": [0, 0, 8, 8]}}}"##;

        let locked = faces(face, (0, 90, 0), true).unwrap();

        // A quarter further in the world, a quarter further in the texture.
        assert_eq!(
            locked[0].places,
            [[1024, 0], [512, 0], [512, 512], [1024, 512]]
        );
    }

    #[rstest]
    #[case(0, [[0, 0], [0, 1024], [1024, 1024], [1024, 0]])]
    #[case(90, [[0, 1024], [1024, 1024], [1024, 0], [0, 0]])]
    #[case(180, [[1024, 1024], [1024, 0], [0, 0], [0, 1024]])]
    #[case(270, [[1024, 0], [0, 0], [0, 1024], [1024, 1024]])]
    fn a_texture_turns_by_quarters(#[case] rotation: i32, #[case] expected: [[i16; 2]; 4]) {
        let face = format!(
            r##"{{"from": [0, 0, 0], "to": [16, 16, 16],
                "faces": {{"up": {{"texture": "#a", "rotation": {rotation}, "cullface": "up"}}}}}}"##
        );

        let faces = faces(&face, STILL, false).unwrap();

        assert_eq!(faces[0].places, expected);
        assert_eq!(faces[0].covers(), Some(Side::Up));
        assert_eq!(faces[0].is_plain(), rotation == 0);
    }

    #[test]
    fn a_plants_plane_keeps_its_width_and_is_lit_from_above() {
        let plane = r##"{"from": [1.3, 0, 8], "to": [14.7, 16, 8],
            "rotation": {"origin": [8, 8, 8], "axis": "y", "angle": 45, "rescale": true},
            "shade_direction_override": "up",
            "faces": {"north": {"texture": "#a", "uv": [0, 0, 16, 16]}}}"##;

        let faces = faces(plane, STILL, false).unwrap();

        // 1.3 and 14.7 sixteenths, on both axes.
        assert_eq!(faces[0].corners[0], [941, 1024, 83]);
        assert_eq!(faces[0].corners[2], [83, 0, 941]);
        assert_eq!(faces[0].shade, Side::Up);
        assert_eq!(faces[0].cull, None);
    }

    #[test]
    fn a_torch_on_a_wall_leans_into_the_block() {
        let torch = r##"{"from": [-2, 2, 6], "to": [2, 12, 10],
            "rotation": {"origin": [0, 2, 8], "axis": "z", "angle": -30},
            "faces": {"east": {"texture": "#a"}}}"##;

        let faces = faces(torch, STILL, false).unwrap();

        let [top, bottom, ..] = faces[0].corners;
        assert!(
            top[0] > bottom[0] && top[1] > bottom[1],
            "{top:?} {bottom:?}"
        );
    }

    /// Two corners of a plate: one above the origin, one as far from it on all three axes.
    #[rstest]
    #[case::x("x", 90, false, [512, 512, 768], [768, 256, 768])]
    #[case::y("y", 90, false, [512, 768, 512], [768, 768, 256])]
    #[case::z("z", 90, false, [256, 512, 512], [256, 768, 768])]
    #[case::x_stretched("x", 45, true, [512, 768, 768], [768, 512, 1024])]
    #[case::y_stretched("y", 45, true, [512, 768, 512], [1024, 768, 512])]
    #[case::z_stretched("z", 45, true, [256, 768, 512], [512, 1024, 768])]
    fn a_box_turns_counterclockwise_around_each_axis(
        #[case] axis: &str,
        #[case] angle: i32,
        #[case] rescale: bool,
        #[case] above: [i16; 3],
        #[case] away: [i16; 3],
    ) {
        let plate = format!(
            r##"{{"from": [8, 12, 8], "to": [12, 12, 12],
                "rotation": {{"axis": "{axis}", "angle": {angle}, "rescale": {rescale}}},
                "faces": {{"up": {{"texture": "#a"}}}}}}"##
        );

        let corners = faces(&plate, STILL, false).unwrap()[0].corners;

        assert_eq!((corners[0], corners[2]), (above, away));
    }

    #[test]
    fn a_box_turns_around_x_then_y_then_z() {
        let turned = |rotation: &str| {
            let json = format!(
                r##"{{"from": [8, 8, 0], "to": [9, 9, 16], "rotation": {{"origin": [8, 8, 8], {rotation}}},
                    "faces": {{"up": {{"texture": "#a"}}}}}}"##
            );
            faces(&json, STILL, false).unwrap()[0].corners
        };

        assert_eq!(turned(r#""x": 90"#), turned(r#""axis": "x", "angle": 90"#));
        assert_ne!(turned(r#""x": 90, "y": 90"#), turned(r#""x": 0, "y": 90"#));
        // Half a turn around x and z is half a turn around y, whichever comes first.
        assert_eq!(turned(r#""x": 180, "z": -180"#), turned(r#""y": 180"#));
    }

    #[test]
    fn a_face_without_an_area_isnt_drawn() {
        let flat = cube([0, 8, 0], [16, 8, 16], &SIDES, "");

        let sides: Vec<_> = faces(&flat, STILL, false)
            .unwrap()
            .iter()
            .map(|face| face.shade)
            .collect();

        assert_eq!(sides, [Side::Down, Side::Up]);
    }

    #[rstest]
    #[case::a_box_too_far_out(cube([0; 3], [16, 33, 16], &["up"], ""))]
    #[case::turned_too_far_out(cube(
        [0; 3], [16; 3], &["up"],
        r#", "rotation": {"origin": [900, 0, 0], "axis": "y", "angle": 90}"#
    ))]
    #[case::stretched_over_two_axes(cube(
        [0; 3], [16; 3], &["up"], r#", "rotation": {"x": 45, "y": 45, "rescale": true}"#
    ))]
    #[case::a_texture_turned_a_little(
        r##"{"from": [0, 0, 0], "to": [16, 16, 16],
            "faces": {"up": {"texture": "#a", "rotation": 45}}}"##.to_owned()
    )]
    #[case::a_place_outside_the_texture(
        r##"{"from": [0, 0, 0], "to": [16, 16, 16],
            "faces": {"up": {"texture": "#a", "uv": [0, 0, 16, 1e9]}}}"##.to_owned()
    )]
    #[case::no_such_texture(
        r##"{"from": [0, 0, 0], "to": [16, 16, 16], "faces": {"up": {"texture": "#b"}}}"##
            .to_owned()
    )]
    fn what_cant_be_drawn_is_unreadable(#[case] element: String) {
        assert_eq!(faces(&element, STILL, false), Err(Fault::Unreadable));
    }

    #[test]
    fn a_number_is_rounded_to_the_nearest_whole_one() {
        for (value, expected) in [
            (0.0, 0),
            (-0.0, 0),
            (0.4, 0),
            (0.6, 1),
            (-0.6, -1),
            (-3.0, -3),
            (972.8, 973),
            (4_096.0, 4_096),
            (-4_096.0, -4_096),
        ] {
            assert_eq!(rounded(value), Some(expected), "{value}");
        }
        for value in [4_096.1, -4_097.0, 1e300, f64::NAN, f64::INFINITY] {
            assert_eq!(rounded(value), None, "{value}");
        }
    }

    proptest! {
        #[test]
        fn rounding_is_what_the_language_does(value in -4_096.0..4_096.0_f64) {
            let expected = value.round_ties_even();
            prop_assert_eq!(rounded(value).map(f64::from), Some(expected + 0.0));
        }

        /// Turned in whole quarters, a cube's faces stay the six sides, and locked they
        /// stay plain.
        #[test]
        fn a_turned_cube_stays_a_cube(x in 0..4, y in 0..4, z in 0..4) {
            let element = cube([0; 3], [16; 3], &SIDES, "");
            let turn = (x * 90, y * 90, z * 90);

            let locked = faces(&element, turn, true).unwrap();
            let turned = faces(&element, turn, false).unwrap();

            for faces in [&locked, &turned] {
                let mut hit = 0;
                for face in faces {
                    let side = face.covers().unwrap();
                    prop_assert_eq!(face.cull, Some(side));
                    prop_assert_eq!(face.shade, side);
                    hit |= side.bit();
                }
                prop_assert_eq!(hit, 0b11_1111);
            }
            prop_assert!(locked.iter().all(Face::is_plain));
        }
    }
}
