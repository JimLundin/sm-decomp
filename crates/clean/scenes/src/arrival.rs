mod arrive;
mod fade;
mod her_block;
mod new_game;
mod report;
mod start;
pub mod state;
mod status_bar;

pub use crate::fade_rhythm::Rules;
pub use new_game::{NewGameStart, a_new_game_begins};
pub use report::{Arrival, ArrivalReport};
pub use start::{ArrivalSuitColours, LoadingNews, Start};
pub use status_bar::StatusBarUp;

use crate::arrival::state::{ArrivalStage, ArrivalState};
use render::Palette;
use types::Set;

pub fn step(
    state: &mut ArrivalState,
    news: Set<LoadingNews>,
    start: &Start,
    suit: &ArrivalSuitColours,
    goal: &Palette,
    rules: Rules,
) -> ArrivalReport {
    let (status_bar_up, arrival) = match state.stage {
        ArrivalStage::Preparing => preparing_frame(state, news, start, suit, goal, rules),
        ArrivalStage::FadingIn => {
            fade::fade_in_frame(state, rules);
            (None, None)
        }
        ArrivalStage::Playing => (None, None),
    };
    ArrivalReport {
        status_bar_up,
        arrival,
        brightness: state.brightness,
        play_begins: state.stage == ArrivalStage::Playing,
    }
}

fn preparing_frame(
    state: &mut ArrivalState,
    news: Set<LoadingNews>,
    start: &Start,
    suit: &ArrivalSuitColours,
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
