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
use types::Set;
use types::options::FileBegins;

pub fn step(
    state: &mut OptionsState,
    frame_end: FrameEnd,
    begins: FileBegins,
) -> Result<Vec<EffectOffer>, NextPiece> {
    in_menu(state.stage)?;
    let mut played = *state;
    let mut sounds = Vec::new();
    for &pressed in menu::finished_frames(&frame_end) {
        in_menu(played.stage)?;
        let actions = menu::actions(pressed);
        played.stage = finished_frame(&mut played, actions, begins, &mut sounds);
    }
    *state = played;
    Ok(sounds)
}

const fn in_menu(stage: OptionsStage) -> Result<(), NextPiece> {
    match stage.way_out() {
        Some(way_out) => Err(NextPiece(way_out)),
        None => Ok(()),
    }
}

fn finished_frame(
    state: &mut OptionsState,
    actions: Set<MenuAction>,
    begins: FileBegins,
    sounds: &mut Vec<EffectOffer>,
) -> OptionsStage {
    let OptionsState {
        stage,
        screen,
        settings,
    } = state;
    match *stage {
        OptionsStage::Loading(load_step) => load::load(load_step),
        OptionsStage::Brightening(cursor) => load::brighten(screen, cursor),
        OptionsStage::Choosing(_) => choosing::choose(state, actions, begins, sounds),
        OptionsStage::Special(cursor) => {
            special::special_settings(cursor, actions, settings, sounds)
        }
        OptionsStage::DissolvingOut(dissolving) => dissolve::darken(screen, dissolving),
        OptionsStage::DissolvingIn(dissolving) => dissolve::brighten(screen, dissolving),
        OptionsStage::Leaving { begins: first, .. } => {
            leave::darken(screen, *stage, leave::into_game(first))
        }
        OptionsStage::Returning(_) => leave::darken(screen, *stage, WayOut::FileSelectAgain),
        OptionsStage::HandedOn(way_out) => OptionsStage::HandedOn(way_out),
    }
}
