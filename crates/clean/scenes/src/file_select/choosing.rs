use crate::file_select::phase::{HelmetTurn, MenuItem, MenuPhase, TurnLeft, WayOut};
use crate::file_select::state::MenuState;
use types::Set;
use types::file_select::Slot;

use crate::file_select::cursor;
use crate::file_select::report::FileSelectReport;
use crate::menu::{CursorStep, MenuAction};
use sound::{CueId, EffectOffer};

const CURSOR_OFFER: EffectOffer = EffectOffer::usual(CueId::MenuCursor);
const BACK_OFFERS: &[EffectOffer] = &[CURSOR_OFFER, CURSOR_OFFER];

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
        Some(MenuAction::Back) => go_out(menu, WayOut::TitleReturns, BACK_OFFERS),
        Some(MenuAction::Sideways) | None => FileSelectReport::NOTHING,
    }
}

fn press_item(menu: &mut MenuState, turn: HelmetTurn) -> FileSelectReport {
    match menu.cursor {
        MenuItem::File(slot) => choose_file(menu, slot, turn),
        MenuItem::Copy => go_out(menu, WayOut::CopyBegins, &[CURSOR_OFFER]),
        MenuItem::Clear => go_out(menu, WayOut::ClearBegins, &[CURSOR_OFFER]),
        MenuItem::Exit => go_out(menu, WayOut::TitleReturns, &[]),
    }
}

fn choose_file(menu: &mut MenuState, slot: Slot, turn: HelmetTurn) -> FileSelectReport {
    menu.phase = MenuPhase::Confirming {
        chosen: slot,
        turn_left: TurnLeft::whole(turn),
    };
    FileSelectReport::asking(&[EffectOffer::usual(CueId::FileChosen)])
}

fn move_cursor(menu: &mut MenuState, step: CursorStep) -> FileSelectReport {
    menu.cursor = cursor::stepped(menu.cursor, step, menu.copy_and_clear);
    FileSelectReport::asking(&[CURSOR_OFFER])
}

fn go_out(menu: &mut MenuState, way: WayOut, sounds: &[EffectOffer]) -> FileSelectReport {
    menu.phase = MenuPhase::Out(way);
    FileSelectReport::asking(sounds)
}
