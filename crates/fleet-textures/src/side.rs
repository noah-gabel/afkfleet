//! The six sides of a block, and turning a block by quarters.

use std::ops::Neg;

use serde::Deserialize;

/// A side of a block. Its number is the pack's: whoever changes one changes
/// the layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub(crate) enum Side {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl Side {
    pub(crate) const ALL: [Self; 6] = [
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
        Self::West,
        Self::East,
    ];

    /// The step from a block to its neighbour on this side: x to the east,
    /// y up, z to the south.
    pub(crate) const fn step(self) -> [i64; 3] {
        match self {
            Self::Down => [0, -1, 0],
            Self::Up => [0, 1, 0],
            Self::North => [0, 0, -1],
            Self::South => [0, 0, 1],
            Self::West => [-1, 0, 0],
            Self::East => [1, 0, 0],
        }
    }

    /// Its bit in a set of sides.
    pub(crate) const fn bit(self) -> u8 {
        1 << self as u8
    }

    /// The side a face with this normal looks to: the one it's nearest to,
    /// and of two that are as near, up or down before north or south before
    /// west or east. `None` for a face without an area.
    pub(crate) fn nearest([x, y, z]: [i64; 3]) -> Option<Self> {
        let (across, high, deep) = (x.abs(), y.abs(), z.abs());
        let pick = |value: i64, low, up| if value < 0 { low } else { up };
        if across.max(high).max(deep) == 0 {
            None
        } else if high >= across && high >= deep {
            Some(pick(y, Self::Down, Self::Up))
        } else if deep >= across {
            Some(pick(z, Self::North, Self::South))
        } else {
            Some(pick(x, Self::West, Self::East))
        }
    }
}

/// How a blockstate turns a model: quarters around x, then around y, then
/// around z.
///
/// Around x, up goes to the north; around y, north goes to the east; around
/// z, up goes to the east. Minecraft 26.4.1 turns around x and y together
/// in many places, and around z in one, alone: the order of z after the
/// other two is a guess no block of that version shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Turn {
    x: u8,
    y: u8,
    z: u8,
}

impl Turn {
    /// `None` unless every angle, in degrees, is of whole quarters.
    pub(crate) fn of_degrees(x: i32, y: i32, z: i32) -> Option<Self> {
        let quarters = |degrees: i32| {
            (degrees % 90 == 0)
                .then(|| u8::try_from(degrees.rem_euclid(360) / 90).ok())
                .flatten()
        };
        Some(Self {
            x: quarters(x)?,
            y: quarters(y)?,
            z: quarters(z)?,
        })
    }

    /// Turns a step around the origin.
    pub(crate) fn step<T: Neg<Output = T> + Copy>(self, mut step: [T; 3]) -> [T; 3] {
        for _ in 0..self.x {
            let [x, y, z] = step;
            step = [x, z, -y];
        }
        for _ in 0..self.y {
            let [x, y, z] = step;
            step = [-z, y, x];
        }
        for _ in 0..self.z {
            let [x, y, z] = step;
            step = [y, -x, z];
        }
        step
    }

    /// Turns a point, in sixteenths of a block, around the block's middle.
    pub(crate) fn point(self, point: [f64; 3]) -> [f64; 3] {
        self.step(point.map(|value| value - 8.0))
            .map(|value| value + 8.0)
    }

    /// The side that `side` goes to.
    pub(crate) fn side(self, side: Side) -> Side {
        Side::nearest(self.step(side.step())).unwrap_or(side)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::up_to_the_north(90, 0, 0, Side::Up, Side::North)]
    #[case::north_to_the_ground(90, 0, 0, Side::North, Side::Down)]
    #[case::north_to_the_east(0, 90, 0, Side::North, Side::East)]
    #[case::back_again(0, -90, 0, Side::East, Side::North)]
    #[case::x_before_y(90, 90, 0, Side::Up, Side::East)]
    #[case::upside_down(0, 0, 180, Side::Up, Side::Down)]
    #[case::a_whole_turn(360, 0, 0, Side::Up, Side::Up)]
    fn a_turn_moves_a_side(
        #[case] x: i32,
        #[case] y: i32,
        #[case] z: i32,
        #[case] from: Side,
        #[case] to: Side,
    ) {
        assert_eq!(Turn::of_degrees(x, y, z).unwrap().side(from), to);
    }

    #[test]
    fn a_turn_is_of_whole_quarters() {
        assert_eq!(Turn::of_degrees(45, 0, 0), None);
        assert_eq!(Turn::of_degrees(0, 1, 0), None);
        assert_eq!(Turn::of_degrees(0, 0, 359), None);
    }

    #[test]
    fn a_side_is_nearest_to_its_own_step() {
        for side in Side::ALL {
            assert_eq!(Side::nearest(side.step()), Some(side));
        }
        assert_eq!(Side::nearest([0, 0, 0]), None);
        // A plant's crossed planes look between two sides: always the same of the two.
        assert_eq!(Side::nearest([5, 0, 5]), Some(Side::South));
        assert_eq!(Side::nearest([-5, 0, -5]), Some(Side::North));
    }
}
