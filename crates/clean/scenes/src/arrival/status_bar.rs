use crate::arrival::state::{ArrivalState, PauseFrames, StatusBarWait};
use render::Palette;

use crate::fade_rhythm::Rules;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusBarUp {
    pub goal: Palette,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MusicPause {
    Waiting,
    Begins,
}

pub(crate) enum StatusBarTurn {
    Unpublished(StatusBarWait),
    Published,
}

impl StatusBarWait {
    const fn after_pause(self, pause: MusicPause) -> StatusBarTurn {
        match (self, pause) {
            (Self::NotBegun, MusicPause::Begins) => {
                StatusBarTurn::Unpublished(Self::Pausing(PauseFrames::FIRST))
            }
            (Self::Pausing(frames), _) => match frames.one_more() {
                Some(next) => StatusBarTurn::Unpublished(Self::Pausing(next)),
                None => StatusBarTurn::Published,
            },
            (Self::NotBegun, MusicPause::Waiting) | (Self::Up, _) => {
                StatusBarTurn::Unpublished(self)
            }
        }
    }
}

impl ArrivalState {
    pub(crate) const fn advance_status_bar(
        &mut self,
        pause: MusicPause,
        rules: Rules,
    ) -> StatusBarTurn {
        let turn = self.status_bar.after_pause(pause);
        match turn {
            StatusBarTurn::Unpublished(wait) => self.status_bar = wait,
            StatusBarTurn::Published => {
                self.status_bar = StatusBarWait::Up;
                self.count = rules.rhythm;
            }
        }
        turn
    }
}
