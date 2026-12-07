use crate::file_select::state::MenuState;
use types::Set;
use types::file_select::{MenuPhase, Slot, TurnLeft};

use crate::file_select::report::FileSelectReport;
use crate::menu::MenuAction;

pub fn turn(
    menu: &mut MenuState,
    chosen: Slot,
    turn_left: TurnLeft,
    pressed: Set<MenuAction>,
) -> FileSelectReport {
    menu.phase = match turn_left.counted_down() {
        Some(left) if !pressed[MenuAction::Choose] => MenuPhase::Confirming {
            chosen,
            turn_left: left,
        },
        Some(_) | None => MenuPhase::Leaving,
    };
    FileSelectReport::NOTHING
}
