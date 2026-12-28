use crate::arrival::state::ArrivalState;
use render::Palette;
use render::light::ScreenLight;
use types::{Facing, Pair, Px, StationId};

use crate::arrival::start::Start;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewGameStart {
    pub place: Pair<Px>,
    pub prior_centre: Pair<Px>,
    pub facing: Facing,
    pub view: Pair<Px>,
    pub remembered: Pair<Px>,
    pub station: StationId,
    pub goal: Palette,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewGameBegun {
    pub state: ArrivalState,
    pub start: NewGameStart,
}

#[must_use]
pub const fn a_new_game_begins(
    brightness: ScreenLight,
    goal: Palette,
    start: &Start,
) -> NewGameBegun {
    let handed_on = NewGameStart {
        place: start.place,
        prior_centre: start.place,
        facing: Facing::Screen,
        view: start.view,
        remembered: start.place,
        station: start.station,
        goal,
    };
    NewGameBegun {
        state: ArrivalState::new_game(brightness),
        start: handed_on,
    }
}
