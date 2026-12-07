use types::Set;
use types::file_select::{HelmetTurn, MenuItem, MenuPhase, MenuState, Slot, TurnLeft, WayOut};

use crate::file_select::cursor::{self, CursorStep};
use crate::file_select::report::FrameReport;
use crate::menu::{MenuAction, MenuSound};

const BACK_SOUNDS: &[MenuSound] = &[MenuSound::CursorMoved, MenuSound::CursorMoved];

pub fn choose(menu: &mut MenuState, pressed: Set<MenuAction>, turn: HelmetTurn) -> FrameReport {
    let first = pressed
        .iter()
        .find_map(|(action, &is_in)| is_in.then_some(action));
    match first {
        Some(MenuAction::Choose) => press_item(menu, turn),
        Some(MenuAction::Up) => move_cursor(menu, CursorStep::Up),
        Some(MenuAction::Down) => move_cursor(menu, CursorStep::Down),
        Some(MenuAction::Back) => go_out(menu, WayOut::TitleReturns, BACK_SOUNDS),
        Some(MenuAction::Sideways) | None => FrameReport::NOTHING,
    }
}

fn press_item(menu: &mut MenuState, turn: HelmetTurn) -> FrameReport {
    match menu.cursor {
        MenuItem::File(slot) => choose_file(menu, slot, turn),
        MenuItem::Copy => go_out(menu, WayOut::CopyBegins, &[MenuSound::CursorMoved]),
        MenuItem::Clear => go_out(menu, WayOut::ClearBegins, &[MenuSound::CursorMoved]),
        MenuItem::Exit => go_out(menu, WayOut::TitleReturns, &[]),
    }
}

fn choose_file(menu: &mut MenuState, slot: Slot, turn: HelmetTurn) -> FrameReport {
    menu.phase = MenuPhase::Confirming {
        chosen: slot,
        turn_left: TurnLeft::whole(turn),
    };
    FrameReport::asking(&[MenuSound::ChoiceMade])
}

fn move_cursor(menu: &mut MenuState, step: CursorStep) -> FrameReport {
    menu.cursor = cursor::stepped(menu.cursor, step, menu.copy_and_clear);
    FrameReport::asking(&[MenuSound::CursorMoved])
}

fn go_out(menu: &mut MenuState, way: WayOut, sounds: &[MenuSound]) -> FrameReport {
    menu.phase = MenuPhase::Out(way);
    FrameReport::asking(sounds)
}
