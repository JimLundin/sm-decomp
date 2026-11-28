//! Spec: `TheStatusBarGoesUp`. The music pause in the dark, and the status bar going up after it.

use types::arrival::{ArrivalState, PauseFrames, StatusBarWait};
use types::{Palette, RowColours};

use crate::her_block::with_her_block;
use crate::rules::Rules;

/// Spec: `TheStatusBarGoesUp`. The status bar goes up: reported on that frame only, for the
/// HUD (interface-hud `NewFileStatusBar`, `NewFileMiniMap`) and world-doors' palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusBarUp {
    /// The screen's goal colours now: her block, 192 to 207, the start's own sixteen in order,
    /// every other goal colour left as it was.
    pub goal: Palette,
}

/// Spec: `TheStatusBarGoesUp`. A frame of the status bar's wait while the start is prepared.
///
/// The pause begins on the frame the loader says so, and then counts its frames whatever the
/// loader says. On the frame after the pause's twentieth the status bar goes up: the fade's
/// count starts from the rhythm and her block's goal colours take the start's own. Once up, it
/// stays up.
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
