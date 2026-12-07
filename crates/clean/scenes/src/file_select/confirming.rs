use types::Set;
use types::file_select::{MenuPhase, MenuState, Slot, TurnLeft};

use crate::file_select::input::MenuAction;
use crate::file_select::report::FrameReport;

pub fn turn(
    menu: &mut MenuState,
    chosen: Slot,
    turn_left: TurnLeft,
    pressed: Set<MenuAction>,
) -> FrameReport {
    menu.phase = match turn_left.counted_down() {
        Some(left) if !pressed[MenuAction::Choose] => MenuPhase::Confirming {
            chosen,
            turn_left: left,
        },
        Some(_) | None => MenuPhase::Leaving,
    };
    FrameReport::NOTHING
}
