pub mod progress;

use render::Colour;
use types::{Pair, Px};

use crate::door::{CeresDoor, DoorProgram, DoorVariant, Placement};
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
    pub(crate) fn prepare(self, door_program: &DoorProgram) -> GetawayBackdrop {
        GetawayBackdrop {
            left_wall: CeresDoor::place(
                DoorVariant::WallLeft,
                self.left_wall,
                Stage::Calm,
                door_program,
            ),
            right_wall: CeresDoor::place(
                DoorVariant::WallRight,
                self.right_wall,
                Stage::Calm,
                door_program,
            ),
        }
    }
}
