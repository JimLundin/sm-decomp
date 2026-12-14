use crate::file_select::phase::{HelmetTurn, MenuItem, MenuPhase, TurnLeft, WayOut};
use crate::file_select::state::MenuState;
use types::Set;
use types::file_select::Slot;

use crate::file_select::cursor;
use crate::file_select::report::FileSelectReport;
use crate::menu::{CursorStep, MenuAction, MenuSound};

const BACK_SOUNDS: &[MenuSound] = &[MenuSound::CursorMoved, MenuSound::CursorMoved];

pub fn choose(
    menu: &mut MenuState,
    pressed: Set<MenuAction>,
    turn: HelmetTurn,
) -> FileSelectReport {
    let first = pressed
        .iter()
        .find_map(|(action, &is_in)| if is_in { Some(action) } else { None });
    match first {
        Some(MenuAction::Choose) => press_item(menu, turn),
        Some(MenuAction::Up) => move_cursor(menu, CursorStep::Up),
        Some(MenuAction::Down) => move_cursor(menu, CursorStep::Down),
        Some(MenuAction::Back) => go_out(menu, WayOut::TitleReturns, BACK_SOUNDS),
        Some(MenuAction::Sideways) | None => FileSelectReport::NOTHING,
    }
}

fn press_item(menu: &mut MenuState, turn: HelmetTurn) -> FileSelectReport {
    match menu.cursor {
        MenuItem::File(slot) => choose_file(menu, slot, turn),
        MenuItem::Copy => go_out(menu, WayOut::CopyBegins, &[MenuSound::CursorMoved]),
        MenuItem::Clear => go_out(menu, WayOut::ClearBegins, &[MenuSound::CursorMoved]),
        MenuItem::Exit => go_out(menu, WayOut::TitleReturns, &[]),
    }
}

fn choose_file(menu: &mut MenuState, slot: Slot, turn: HelmetTurn) -> FileSelectReport {
    menu.phase = MenuPhase::Confirming {
        chosen: slot,
        turn_left: TurnLeft::whole(turn),
    };
    FileSelectReport::asking(&[MenuSound::ChoiceMade])
}

fn move_cursor(menu: &mut MenuState, step: CursorStep) -> FileSelectReport {
    menu.cursor = cursor::stepped(menu.cursor, step, menu.copy_and_clear);
    FileSelectReport::asking(&[MenuSound::CursorMoved])
}

fn go_out(menu: &mut MenuState, way: WayOut, sounds: &[MenuSound]) -> FileSelectReport {
    menu.phase = MenuPhase::Out(way);
    FileSelectReport::asking(sounds)
}
