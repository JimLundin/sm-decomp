use crate::file_select::phase::{MenuPhase, TurnLeft};
use crate::file_select::state::MenuState;
use types::Set;
use types::file_select::Slot;

use crate::file_select::report::FileSelectReport;
use crate::menu::MenuAction;

impl MenuState {
    pub(crate) fn turn(
        &mut self,
        chosen: Slot,
        turn_left: TurnLeft,
        pressed: Set<MenuAction>,
    ) -> FileSelectReport {
        let remaining = turn_left
            .counted_down()
            .filter(|_| !pressed.contains(MenuAction::Choose));
        self.phase = match remaining {
            Some(successor) => MenuPhase::Confirming {
                chosen,
                turn_left: successor,
            },
            None => MenuPhase::Leaving,
        };
        FileSelectReport::NOTHING
    }
}
