use crate::arrival::state::{ArrivalState, PauseFrames, StatusBarWait};
use types::{Palette, RowColours};

use crate::arrival::her_block::with_her_block;
use crate::arrival::rules::Rules;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusBarUp {
    pub goal: Palette,
}

pub fn the_status_bar_goes_up(
    state: &mut ArrivalState,
    pause_begins: bool,
    own: &RowColours,
    goal: &Palette,
    rules: Rules,
) -> Option<StatusBarUp> {
    match state.status_bar {
        StatusBarWait::NotBegun => {
            if pause_begins {
                state.status_bar = StatusBarWait::Pausing(PauseFrames::FIRST);
            }
            None
        }
        StatusBarWait::Pausing(frames) => {
            if let Some(frames) = frames.one_more() {
                state.status_bar = StatusBarWait::Pausing(frames);
                return None;
            }
            state.status_bar = StatusBarWait::Up;
            state.count = rules.rhythm;
            Some(StatusBarUp {
                goal: with_her_block(goal, own),
            })
        }
        StatusBarWait::Up => None,
    }
}
