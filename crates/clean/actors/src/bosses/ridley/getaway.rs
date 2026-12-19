pub mod progress;

use render::Colour;
use types::{Pair, Px, Side};

use crate::door::{CeresDoor, DoorKind, Placement};
use crate::population::stage::Stage;

const BODY_COLOURS: usize = 15;
const WALL_COLOURS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct GetawayContent {
    pub left_wall: Pair<Px>,
    pub right_wall: Pair<Px>,
    pub body_colours: [Colour; BODY_COLOURS],
    pub wall_colours: [Colour; WALL_COLOURS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetawayBackdrop {
    pub left_wall: Placement,
    pub right_wall: Placement,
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
        }
    }
}
