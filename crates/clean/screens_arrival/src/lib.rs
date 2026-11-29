#![cfg(not(doctest))]
//! Her arrival at Ceres as a new game begins: the screen stays dark while the start is made
//! ready and the status bar goes up in the dark, she appears at the top of the station's shaft
//! facing the screen, the picture comes up from black over a second, and then she plays.
//!
//! The State the caller carries is `types::arrival::ArrivalState`. `a_new_game_begins` makes it
//! as the flight hands on; `step` runs one frame of it.

mod arrive;
pub mod catalogue;
mod fade;
mod her_block;
mod new_game;
mod report;
mod rules;
mod start;
mod status_bar;
#[cfg(test)]
mod vectors;

pub use new_game::{NewGameStart, a_new_game_begins};
pub use report::{Arrival, Report};
pub use rules::Rules;
pub use start::{LoadingNews, Start, SuitColours};
pub use status_bar::StatusBarUp;

use types::arrival::{ArrivalStage, ArrivalState};
use types::{Palette, Set};

/// One frame of the arrival, as the game finishes it.
///
/// The State moves on and the frame's outputs are reported. `news` is what the start's loading
/// reports this frame; `goal` is the screen's goal colours as they stand.
///
/// - Spec: `StartsInTheDark`. While the start is being made ready the stage, the brightness and
///   the fade's count are left as they are, but for what the status bar's going up sets.
/// - Spec: `PictureBrightens`, then `PlayBegins`, on each frame of the fade in.
/// - Spec: `PlayBegins`. Once she plays, the arrival keeps its State as it is.
pub fn step(
    state: &mut ArrivalState,
    news: Set<LoadingNews>,
    start: &Start,
    suit: &SuitColours,
    goal: &Palette,
    rules: Rules,
) -> Report {
    let (status_bar_up, arrival) = match state.stage {
        ArrivalStage::Preparing => preparing_frame(state, news, start, suit, goal, rules),
        ArrivalStage::FadingIn => {
            fade::fade_in_frame(state, rules);
            (None, None)
        }
        ArrivalStage::Playing => (None, None),
    };
    Report {
        status_bar_up,
        arrival,
        brightness: state.brightness,
        play_begins: state.stage == ArrivalStage::Playing,
    }
}

/// A frame of the preparation, in the dark.
///
/// - Spec: `TheStatusBarGoesUp`. The status bar's wait takes its step.
/// - Spec: `ArrivesAtTheTop`. On the frame the start is ready she arrives.
///
/// On a frame where both happen neither reads what the other leaves, so their order decides
/// nothing anyone sees: both start the fade's count from the rhythm, and the screen's colours
/// she arrives with are the same whichever goal her block holds, since her suit's sixteen go
/// over it. So the arrival reads the goal as it stands, while the status bar's report carries
/// her block's goal, the start's own sixteen, to world-doors.
fn preparing_frame(
    state: &mut ArrivalState,
    news: Set<LoadingNews>,
    start: &Start,
    suit: &SuitColours,
    goal: &Palette,
    rules: Rules,
) -> (Option<StatusBarUp>, Option<Arrival>) {
    let status_bar_up = status_bar::the_status_bar_goes_up(
        state,
        news[LoadingNews::MusicPauseBegins],
        &start.own,
        goal,
        rules,
    );
    let arrival = news[LoadingNews::StartReady]
        .then(|| arrive::arrives_at_the_top(state, start, suit, goal, rules));
    (status_bar_up, arrival)
}
