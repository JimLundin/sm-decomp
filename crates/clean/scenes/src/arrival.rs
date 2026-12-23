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
use crate::arrival::status_bar::{MusicPause, StatusBarTurn};
use render::{OwnerSets, Palette, SeenColours};
use types::Set;

#[derive(Clone, Copy, Debug)]
pub struct ArrivalScene<'a> {
    pub start: &'a Start,
    pub suit: &'a SeenColours,
    pub sets: &'a OwnerSets,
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

impl ArrivalScene<'_> {
    pub fn step(
        self,
        state: &mut ArrivalState,
        news: Set<LoadingNews>,
        goal: &Palette,
    ) -> ArrivalReport {
        let ArrivalPublications {
            status_bar_up,
            arrival,
        } = match state.stage {
            ArrivalStage::Preparing => self.preparing_frame(state, news, goal),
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
        self,
        state: &mut ArrivalState,
        news: Set<LoadingNews>,
        goal: &Palette,
    ) -> ArrivalPublications {
        let pause = if news.contains(LoadingNews::MusicPauseBegins) {
            MusicPause::Begins
        } else {
            MusicPause::Waiting
        };
        let status_bar_up = match state.advance_status_bar(pause, self.rules) {
            StatusBarTurn::Unpublished(_) => None,
            StatusBarTurn::Published => Some(StatusBarUp {
                goal: her_block::with_her_block(goal, &self.start.own),
            }),
        };
        let arrival = if news.contains(LoadingNews::StartReady) {
            let goal_now = match &status_bar_up {
                Some(up) => &up.goal,
                None => goal,
            };
            state.begin_fade_in(self.rules);
            Some(arrive::at_the_top(
                self.start, self.suit, goal_now, self.sets,
            ))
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
