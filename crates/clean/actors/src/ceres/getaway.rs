use render::Colour;
use types::{Pair, Px, Side};

use crate::ceres::door::{CeresDoor, DoorKind, Placement};
use crate::ceres::station::Stage;

const BODY_COLOURS: usize = 15;
const WALL_COLOURS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayContent {
    pub left_wall: Pair<Px>,
    pub right_wall: Pair<Px>,
    pub body_colours: [Colour; BODY_COLOURS],
    pub wall_colours: [Colour; WALL_COLOURS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayColours {
    pub background_body: [Colour; BODY_COLOURS],
    pub background_walls: [Colour; WALL_COLOURS],
    pub sprite_walls: [Colour; WALL_COLOURS],
}

impl GetawayColours {
    pub const FIRST_INDEX: usize = 1;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayBackdrop {
    pub left_wall: Placement,
    pub right_wall: Placement,
    pub colours: GetawayColours,
}

impl GetawayContent {
    pub(crate) const fn prepare(self) -> GetawayBackdrop {
        GetawayBackdrop {
            left_wall: CeresDoor::place(
                DoorKind::GetawayWall,
                Side::Left,
                self.left_wall,
                Stage::Calm,
            ),
            right_wall: CeresDoor::place(
                DoorKind::GetawayWall,
                Side::Right,
                self.right_wall,
                Stage::Calm,
            ),
            colours: GetawayColours {
                background_body: self.body_colours,
                background_walls: self.wall_colours,
                sprite_walls: self.wall_colours,
            },
        }
    }
}
