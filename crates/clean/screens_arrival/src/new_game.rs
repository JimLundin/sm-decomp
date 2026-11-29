//! Spec: `ANewGameBegins`. The new game begins as the flight hands on.

use types::arrival::ArrivalState;
use types::brightness::Brightness;
use types::{Facing, Pair, Palette, Px, StationId};

use crate::start::Start;

/// Spec: `ANewGameBegins`. The new game's start, handed to the domains that hold it from then
/// on, as the new game begins only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewGameStart {
    /// Her place, the start's (samus-movement).
    pub place: Pair<Px>,
    /// Her prior centre: the same place (samus-movement).
    pub prior_centre: Pair<Px>,
    /// The way she faces as she is made: the screen (samus-movement).
    pub facing: Facing,
    /// The view's place, the start's (world-camera).
    pub view: Pair<Px>,
    /// Her place as the camera remembers it: the start's, whole pixels with no fraction
    /// (world-camera).
    pub remembered: Pair<Px>,
    /// The station she starts from, the start's (world-doors).
    pub station: StationId,
    /// The goal colours as the flight handed them on, every one kept (world-doors' palette).
    pub goal: Palette,
}

/// Spec: `ANewGameBegins`. As the flight hands on, the new game begins in the dark.
///
/// The flight hands on the screen's brightness and goal colours. The arrival prepares, with the
/// screen as the flight left it, no fade count and the music pause not begun. Her place is where
/// the start puts her and she faces the screen, and the view is where the start puts it: the
/// arrival hands these on to the domains that make her and the view from them.
///
/// So a blanked screen stays blanked until the fade's first step, and the goal colours the
/// room's loading doesn't write keep what the flight handed on.
#[must_use]
pub const fn a_new_game_begins(
    brightness: Brightness,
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
