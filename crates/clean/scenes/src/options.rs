mod begin;
mod choosing;
mod cursor;
mod dissolve;
mod entry;
mod fade;
mod frame;
mod leave;
mod load;
mod special;
mod stage;
mod state;

use crate::menu::FrameEnd;
use crate::menu::{self, MenuAction};
pub use begin::{MenuBegins, begin};
pub use entry::HandOn;
pub use frame::{FileStart, NextPiece};
pub use load::{LoadWorkEnd, end_load_work};
use sound::EffectOffer;
pub use stage::{
    BlockSize, DissolveCursor, Dissolving, LoadStep, OptionsItem, OptionsStage, SpecialItem, WayOut,
};
pub use state::OptionsState;
use types::options::FileBegins;
use types::{ControllerButton, Set};

pub fn step(
    state: &mut OptionsState,
    frame_end: FrameEnd,
    begins: FileBegins,
) -> Result<Vec<EffectOffer>, NextPiece> {
    in_menu(state.stage)?;
    let start = Played {
        state: *state,
        sounds: Vec::new(),
    };
    let played = menu::finished_frames(&frame_end)
        .iter()
        .try_fold(start, |run, &pressed| run.frame(pressed, begins))?;
    *state = played.state;
    Ok(played.sounds)
}

/// The menu state and the sounds offered so far across one frame end's finished frames.
struct Played {
    state: OptionsState,
    sounds: Vec<EffectOffer>,
}

impl Played {
    fn frame(
        mut self,
        pressed: Set<ControllerButton>,
        begins: FileBegins,
    ) -> Result<Self, NextPiece> {
        in_menu(self.state.stage)?;
        let actions = menu::actions(pressed);
        let state = finished_frame(self.state, actions, begins, &mut self.sounds);
        Ok(Self { state, ..self })
    }
}

const fn in_menu(stage: OptionsStage) -> Result<(), NextPiece> {
    match stage.way_out() {
        Some(way_out) => Err(NextPiece(way_out)),
        None => Ok(()),
    }
}

fn finished_frame(
    state: OptionsState,
    actions: Set<MenuAction>,
    begins: FileBegins,
    sounds: &mut Vec<EffectOffer>,
) -> OptionsState {
    match state.stage {
        OptionsStage::Loading(load_step) => OptionsState {
            stage: load::load(load_step),
            ..state
        },
        OptionsStage::Brightening(cursor) => load::brighten(state, cursor),
        OptionsStage::Choosing(cursor) => {
            let frame = choosing::Choice {
                cursor,
                actions,
                begins,
            };
            choosing::choose(state, frame, sounds)
        }
        OptionsStage::Special(cursor) => special::choose(state, cursor, actions, sounds),
        OptionsStage::DissolvingOut(dissolving) => dissolve::darken(state, dissolving),
        OptionsStage::DissolvingIn(dissolving) => dissolve::brighten(state, dissolving),
        OptionsStage::Leaving { begins: first, .. } => {
            leave::darken(state, leave::into_game(first))
        }
        OptionsStage::Returning(_) => leave::darken(state, WayOut::FileSelectAgain),
        OptionsStage::HandedOn(_) => state,
    }
}
