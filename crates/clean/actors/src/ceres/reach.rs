use core::num::Wrapping;

use types::{Pair, Px, part_below};

use crate::ceres::her::Her;
use crate::ceres::puff::{PuffFigure, VentFacing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Offsets {
    left: i16,
    top: i16,
    right: i16,
    bottom: i16,
}

const fn edges(left: i16, top: i16, right: i16, bottom: i16) -> Offsets {
    Offsets {
        left,
        top,
        right,
        bottom,
    }
}

const REACHING_FIGURES: usize = 5;

type FacingReach = [Offsets; REACHING_FIGURES];

const DOWN_REACH: FacingReach = [
    edges(-8, 0, 7, 14),
    edges(-8, 0, 7, 23),
    edges(-8, 8, 7, 31),
    edges(-8, 15, 7, 39),
    edges(-8, 23, 6, 38),
];
const LEFT_REACH: FacingReach = [
    edges(-16, -8, -1, 7),
    edges(-24, -8, -2, 7),
    edges(-32, -7, -9, 7),
    edges(-40, -9, -17, 5),
    edges(-40, -11, -26, 2),
];
const RIGHT_REACH: FacingReach = [
    edges(0, -8, 15, 7),
    edges(1, -8, 23, 7),
    edges(9, -8, 31, 7),
    edges(18, -9, 38, 5),
    edges(25, -11, 40, 3),
];
const UP_REACH: FacingReach = [
    edges(-8, -16, 7, -1),
    edges(-8, -23, 7, -2),
    edges(-8, -32, 7, -8),
    edges(-8, -40, 7, -16),
    edges(-8, -40, 6, -24),
];

const fn facing_reach(facing: VentFacing) -> &'static FacingReach {
    match facing {
        VentFacing::Down => &DOWN_REACH,
        VentFacing::Left => &LEFT_REACH,
        VentFacing::Right => &RIGHT_REACH,
        VentFacing::Up => &UP_REACH,
    }
}

const ONE_PIXEL: Offsets = edges(0, 0, 0, 0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    left: Px,
    top: Px,
    right: Px,
    bottom: Px,
}

impl Reach {
    pub(crate) fn of_puff(figure: PuffFigure, facing: VentFacing, vent: Pair<Px>) -> Option<Self> {
        usize::from(figure.get())
            .checked_sub(1)
            .and_then(|row| facing_reach(facing).get(row))
            .map(|offsets| Self::moved(*offsets, vent))
    }

    pub(crate) fn of_placed(vent: Pair<Px>) -> Self {
        Self::moved(ONE_PIXEL, vent)
    }

    fn moved(offsets: Offsets, vent: Pair<Px>) -> Self {
        let at = |position: Px, offset: i16| Wrapping(position.0.wrapping_add_signed(offset));
        Self {
            left: at(vent.x, offsets.left),
            top: at(vent.y, offsets.top),
            right: at(vent.x, offsets.right),
            bottom: at(vent.y, offsets.bottom),
        }
    }

    pub(crate) fn touches(self, her: &Her) -> bool {
        let Pair { x, y } = her.position;
        let half = her.body;
        part_below(self.left.0, (x + half.x).0)
            && !part_below(self.right.0, (x - half.x).0)
            && part_below(self.top.0, (y + half.y).0)
            && !part_below(self.bottom.0, (y - half.y).0)
    }
}
