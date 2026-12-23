mod arrive;
mod entry;
mod fade;
mod her_block;
mod new_game;
mod report;
mod saved;
mod start;
pub mod state;
mod status_bar;

pub use crate::fade_rhythm::Rules;
pub use entry::HandOn;
pub use new_game::{NewGameStart, a_new_game_begins};
pub use report::{Arrival, ArrivalReport};
pub use save_files::SavedStart;
pub use saved::{SavedArrival, SavedArrivalBegun, SavedArrivalStation};
pub use start::{LoadingNews, Start};
pub use status_bar::StatusBarUp;

use crate::arrival::state::{ArrivalStage, ArrivalState};
use render::{OwnerSets, Palette, SeenColours};
use types::Set;

#[derive(Clone, Copy, Debug)]
pub struct ArrivalScene<'a> {
    pub start: &'a Start,
    pub suit: &'a SeenColours,
    pub sets: &'a OwnerSets,
    pub rules: Rules,
}

impl ArrivalScene<'_> {
    pub fn step(
        self,
        state: &mut ArrivalState,
        news: Set<LoadingNews>,
        goal: &Palette,
    ) -> ArrivalReport {
        let (status_bar_up, arrival) = match state.stage {
            ArrivalStage::Preparing => self.preparing_frame(state, news, goal),
            ArrivalStage::FadingIn => {
                fade::fade_in_frame(state, self.rules);
                (None, None)
            }
            ArrivalStage::Playing => (None, None),
        };
        ArrivalReport {
            status_bar_up,
            arrival,
            brightness: state.brightness,
            stage: state.stage,
        }
    }

    fn preparing_frame(
        self,
        state: &mut ArrivalState,
        news: Set<LoadingNews>,
        goal: &Palette,
    ) -> (Option<StatusBarUp>, Option<Arrival>) {
        let pause = if news.contains(LoadingNews::MusicPauseBegins) {
            status_bar::MusicPause::Begins
        } else {
            status_bar::MusicPause::Waiting
        };
        let status_bar_up = match status_bar::advance_wait(&mut state.status_bar, pause) {
            status_bar::StatusBarPublication::NoPublication => None,
            status_bar::StatusBarPublication::PublishStatusBar => {
                state.count = self.rules.rhythm;
                Some(StatusBarUp {
                    goal: her_block::with_her_block(goal, &self.start.own),
                })
            }
        };
        if !news.contains(LoadingNews::StartReady) {
            return (status_bar_up, None);
        }
        let goal_now = match &status_bar_up {
            Some(up) => &up.goal,
            None => goal,
        };
        state.stage = ArrivalStage::FadingIn;
        state.count = self.rules.rhythm;
        let arrival = arrive::at_the_top(self.start, self.suit, goal_now, self.sets);
        (status_bar_up, Some(arrival))
    }
}
