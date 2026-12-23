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
        self.phase = match turn_left.counted_down() {
            Some(left) if !pressed.contains(MenuAction::Choose) => MenuPhase::Confirming {
                chosen,
                turn_left: left,
            },
            Some(_) | None => MenuPhase::Leaving,
        };
        FileSelectReport::NOTHING
    }
}
