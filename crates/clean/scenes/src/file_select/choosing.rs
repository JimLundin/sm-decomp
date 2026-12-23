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

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum FileAction {
    Choose,
    Move(CursorStep),
    Back,
    Idle,
}

impl FileAction {
    fn interpret(pressed: Set<MenuAction>) -> Self {
        let priority = [
            MenuAction::Choose,
            MenuAction::Up,
            MenuAction::Down,
            MenuAction::Back,
        ];
        match priority
            .into_iter()
            .find(|&action| pressed.contains(action))
        {
            Some(MenuAction::Choose) => Self::Choose,
            Some(MenuAction::Up) => Self::Move(CursorStep::Up),
            Some(MenuAction::Down) => Self::Move(CursorStep::Down),
            Some(MenuAction::Back) => Self::Back,
            Some(MenuAction::Sideways) | None => Self::Idle,
        }
    }
}

pub(crate) fn choose(
    menu: &mut MenuState,
    pressed: Set<MenuAction>,
    turn: HelmetTurn,
) -> FileSelectReport {
    match FileAction::interpret(pressed) {
        FileAction::Choose => press_item(menu, turn),
        FileAction::Move(step) => move_cursor(menu, step),
        FileAction::Back => go_out(menu, WayOut::TitleReturns, BACK_OFFERS),
        FileAction::Idle => FileSelectReport::NOTHING,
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
