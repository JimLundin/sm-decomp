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

#[must_use]
pub const fn a_new_game_begins(
    brightness: ScreenLight,
    goal: Palette,
    start: &Start,
) -> (ArrivalState, NewGameStart) {
    let handed_on = NewGameStart {
        place: start.place,
        prior_centre: start.place,
        facing: Facing::Screen,
        view: start.view,
        remembered: start.place,
        station: start.station,
        goal,
    };
    (ArrivalState::new_game(brightness), handed_on)
}
