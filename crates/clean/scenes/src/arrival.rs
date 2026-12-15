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
pub use start::{LoadingNews, Start};
pub use status_bar::StatusBarUp;

use crate::arrival::state::{ArrivalStage, ArrivalState};
use render::{OwnerSets, Palette, SeenColours};
use types::Set;

pub fn step(
    state: &mut ArrivalState,
    news: Set<LoadingNews>,
    start: &Start,
    suit: &SeenColours,
    goal: &Palette,
    sets: &OwnerSets,
    rules: Rules,
) -> ArrivalReport {
    let (status_bar_up, arrival) = match state.stage {
        ArrivalStage::Preparing => preparing_frame(state, news, start, suit, goal, sets, rules),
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
    suit: &SeenColours,
    goal: &Palette,
    sets: &OwnerSets,
    rules: Rules,
) -> (Option<StatusBarUp>, Option<Arrival>) {
    let status_bar_up = status_bar::the_status_bar_goes_up(
        state,
        news[LoadingNews::MusicPauseBegins],
        &start.own,
        goal,
        rules,
    );
    let goal_now = match (&status_bar_up, news[LoadingNews::StartReady]) {
        (_, false) => return (status_bar_up, None),
        (Some(up), true) => &up.goal,
        (None, true) => goal,
    };
    let arrival = arrive::arrives_at_the_top(state, start, suit, goal_now, sets, rules);
    (status_bar_up, Some(arrival))
}
