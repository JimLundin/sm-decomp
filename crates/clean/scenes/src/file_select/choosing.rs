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

impl MenuState {
    pub(crate) fn choose(
        &mut self,
        pressed: Set<MenuAction>,
        turn: HelmetTurn,
    ) -> FileSelectReport {
        match FileAction::interpret(pressed) {
            FileAction::Choose => self.press_item(turn),
            FileAction::Move(step) => self.move_cursor(step),
            FileAction::Back => self.go_out(WayOut::TitleReturns, BACK_OFFERS),
            FileAction::Idle => FileSelectReport::NOTHING,
        }
    }

    fn press_item(&mut self, turn: HelmetTurn) -> FileSelectReport {
        match self.cursor {
            MenuItem::File(slot) => self.choose_file(slot, turn),
            MenuItem::Copy => self.go_out(WayOut::CopyBegins, &[CURSOR_OFFER]),
            MenuItem::Clear => self.go_out(WayOut::ClearBegins, &[CURSOR_OFFER]),
            MenuItem::Exit => self.go_out(WayOut::TitleReturns, &[]),
        }
    }

    fn choose_file(&mut self, slot: Slot, turn: HelmetTurn) -> FileSelectReport {
        self.phase = MenuPhase::Confirming {
            chosen: slot,
            turn_left: TurnLeft::whole(turn),
        };
        FileSelectReport::asking(&[EffectOffer::usual(CueId::FileChosen)])
    }

    fn move_cursor(&mut self, step: CursorStep) -> FileSelectReport {
        self.cursor = cursor::stepped(self.cursor, step, self.copy_and_clear);
        FileSelectReport::asking(&[CURSOR_OFFER])
    }

    fn go_out(&mut self, way: WayOut, sounds: &[EffectOffer]) -> FileSelectReport {
        self.phase = MenuPhase::Out(way);
        FileSelectReport::asking(sounds)
    }
}
