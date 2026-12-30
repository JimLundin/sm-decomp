mod arrive;
mod entry;
mod fade;
mod samus_block;
mod new_game;
mod report;
mod saved;
mod start;
pub mod state;
mod status_bar;

pub use crate::fade_rhythm::Rules;
pub use entry::HandOn;
pub use new_game::{NewGameBegun, NewGameStart, new_game_begins};
pub use report::{Arrival, ArrivalReport};
pub use save_files::SavedStart;
pub use saved::{SavedArrival, SavedArrivalBegun, SavedArrivalStation};
pub use start::{LoadingNews, Start};
pub use status_bar::StatusBarUp;

use crate::arrival::state::{ArrivalStage, ArrivalState};
use crate::arrival::status_bar::{MusicPause, StatusBarTurn};
use render::{OwnerSets, Palette, SeenColours};
use types::Set;

#[derive(Clone, Debug)]
pub struct ArrivalScene {
    pub start: Start,
    pub suit: SeenColours,
    pub goal: Palette,
    pub rules: Rules,
}

struct ArrivalPublications {
    status_bar_up: Option<StatusBarUp>,
    arrival: Option<Arrival>,
}

impl ArrivalPublications {
    const NONE: Self = Self {
        status_bar_up: None,
        arrival: None,
    };
}

impl ArrivalScene {
    pub fn step(
        &self,
        state: &mut ArrivalState,
        news: Set<LoadingNews>,
        sets: &OwnerSets,
    ) -> ArrivalReport {
        let ArrivalPublications {
            status_bar_up,
            arrival,
        } = match state.stage {
            ArrivalStage::Preparing => self.preparing_frame(state, news, sets),
            ArrivalStage::FadingIn => {
                state.fade_in_frame(self.rules);
                ArrivalPublications::NONE
            }
            ArrivalStage::Playing => ArrivalPublications::NONE,
        };
        ArrivalReport {
            status_bar_up,
            arrival,
            brightness: state.brightness,
            stage: state.stage,
        }
    }

    fn preparing_frame(
        &self,
        state: &mut ArrivalState,
        news: Set<LoadingNews>,
        sets: &OwnerSets,
    ) -> ArrivalPublications {
        let pause = if news.contains(LoadingNews::MusicPauseBegins) {
            MusicPause::Begins
        } else {
            MusicPause::Waiting
        };
        let status_bar_up = match state.advance_status_bar(pause, self.rules) {
            StatusBarTurn::Unpublished(_) => None,
            StatusBarTurn::Published => Some(StatusBarUp {
                goal: samus_block::with_samus_block(&self.goal, &self.start.own),
            }),
        };
        let arrival = if news.contains(LoadingNews::StartReady) {
            let goal_now = match &status_bar_up {
                Some(up) => &up.goal,
                None => &self.goal,
            };
            state.begin_fade_in(self.rules);
            Some(arrive::at_the_top(&self.start, &self.suit, goal_now, sets))
        } else {
            None
        };
        ArrivalPublications {
            status_bar_up,
            arrival,
        }
    }
}

impl ArrivalState {
    const fn begin_fade_in(&mut self, rules: Rules) {
        self.stage = ArrivalStage::FadingIn;
        self.count = rules.rhythm;
    }
}
