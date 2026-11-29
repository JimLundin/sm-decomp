#![cfg(not(doctest))]
//! The screens-options model, built from its behaviour spec alone: the options menu from the
//! dark frame that ends file select until the menu hands on, one frame end at a time.
//!
//! The State is `types::options::OptionsState`. `begin` starts it on the frame end after file
//! select hands on; each later frame end, `step` advances it and returns what the frame asks to
//! play; once the menu has handed on, a frame end belongs to the piece that follows, and `step`
//! says so.

mod begin;
mod buttons;
mod catalogue;
mod choosing;
mod cursor;
mod dissolve;
mod fade;
mod frame;
mod leave;
mod load;
mod special;

pub use begin::{MenuBegins, begin};
use buttons::Actions;
pub use catalogue::{Behaviour, BehaviourId, behaviour};
pub use frame::{FileStart, MenuSound, NextPiece};
use types::FrameEnd;
use types::options::{FileBegins, OptionsStage, OptionsState, WayOut};

/// One frame end of the options menu: the State advanced, and the sounds asked for, oldest first.
///
/// Each finished frame plays whole, in turn, with the buttons just pressed as it began, in the
/// stage the one before it left; a frame end with no frame finished changes nothing. `begins`
/// is how the chosen file begins, save memory's report, which start game reads.
///
/// # Errors
///
/// After a way out, the frame end belongs to the piece that follows: `NextPiece` names it, and
/// the State is left as it is. So does a frame end whose first finished frame takes a way out
/// (Spec: Order that matters): its second frame is the next piece's first, so the menu plays
/// no part of it and asks for no sound.
pub fn step(
    state: &mut OptionsState,
    frame_end: FrameEnd,
    begins: FileBegins,
) -> Result<Vec<MenuSound>, NextPiece> {
    in_menu(state.stage)?;
    let mut played = *state;
    let mut sounds = Vec::new();
    for &pressed in frame::finished_frames(&frame_end) {
        in_menu(played.stage)?;
        let actions = buttons::actions(pressed);
        played.stage = finished_frame(&mut played, actions, begins, &mut sounds);
    }
    *state = played;
    Ok(sounds)
}

/// Whether the menu still plays a frame in `stage`: once it has handed on, the frame belongs to
/// the piece that follows.
const fn in_menu(stage: OptionsStage) -> Result<(), NextPiece> {
    if let OptionsStage::HandedOn(way_out) = stage {
        return Err(NextPiece(way_out));
    }
    Ok(())
}

/// The stage after a finished frame, each stage by its own entry.
fn finished_frame(
    state: &mut OptionsState,
    actions: Actions,
    begins: FileBegins,
    sounds: &mut Vec<MenuSound>,
) -> OptionsStage {
    let OptionsState {
        stage,
        screen,
        settings,
    } = state;
    match *stage {
        OptionsStage::Loading(load_step) => load::load(load_step),
        OptionsStage::Brightening(cursor) => load::brighten(screen, cursor),
        OptionsStage::Choosing(cursor) => {
            choosing::choose(cursor, actions, begins, settings, sounds)
        }
        OptionsStage::Special(cursor) => {
            special::special_settings(cursor, actions, settings, sounds)
        }
        OptionsStage::DissolvingOut(dissolving) => dissolve::darken(screen, dissolving),
        OptionsStage::DissolvingIn(dissolving) => dissolve::brighten(screen, dissolving),
        OptionsStage::Leaving { begins, .. } => {
            leave::darken(screen, *stage, leave::into_game(begins))
        }
        OptionsStage::Returning(_) => leave::darken(screen, *stage, WayOut::FileSelectAgain),
        OptionsStage::HandedOn(way_out) => OptionsStage::HandedOn(way_out),
    }
}
