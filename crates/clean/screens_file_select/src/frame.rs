//! A frame end of file select: each frame it finished plays in turn, by where file select stands
//! as that frame begins.

use types::file_select::{FileSelectStage, FileSelectState, MenuPhase};
use types::{ControllerButton, FrameEnd, Set};

use crate::input::{self, SaveMemory};
use crate::report::{FrameReport, Unsupported};
use crate::rules::Rules;
use crate::{choosing, confirming, fade, load};

/// File select at one frame end: each frame it finished plays in turn, the whole of the first
/// before the second, and reports for itself. A frame end with no frame finished changes nothing.
///
/// Spec: Order that matters. Each way out belongs to the piece that follows: a frame end after
/// file select went out, or one whose first finished frame takes a way out, is that piece's.
///
/// # Errors
///
/// `Unsupported`, with the way out, where the frame end or its second finished frame comes after
/// file select went out. The State is then left as it was before the frame end.
pub fn frame_end(
    state: &mut FileSelectState,
    end: FrameEnd,
    save: &impl SaveMemory,
    rules: &Rules,
) -> Result<Vec<FrameReport>, Unsupported> {
    // Gone out, even a frame end that finished no frame is the following piece's.
    still_in(*state)?;
    let mut playing = *state;
    let mut reports = Vec::new();
    for &buttons in input::finished_frames(&end) {
        still_in(playing)?;
        reports.push(finished_frame(&mut playing, buttons, save, *rules));
    }
    *state = playing;
    Ok(reports)
}

/// File select, unless it has gone out: then what follows belongs to the piece after the way out.
const fn still_in(state: FileSelectState) -> Result<(), Unsupported> {
    match state.stage {
        FileSelectStage::Menu(menu) => match menu.phase {
            MenuPhase::Out(way) => Err(Unsupported(way)),
            MenuPhase::LoadEnding
            | MenuPhase::Brightening
            | MenuPhase::Choosing
            | MenuPhase::Confirming { .. }
            | MenuPhase::Leaving => Ok(()),
        },
        FileSelectStage::Loading(_) => Ok(()),
    }
}

/// One finished frame, by the entry of the stage it begins in, reading the buttons just pressed
/// as it began. Gone out, a frame is the following piece's, and nothing changes here.
pub fn finished_frame(
    state: &mut FileSelectState,
    pressed: Set<ControllerButton>,
    save: &impl SaveMemory,
    rules: Rules,
) -> FrameReport {
    let menu = match state.stage {
        FileSelectStage::Loading(step) => {
            let (next_stage, report) =
                load::load_frame(step, &mut state.screen, save, rules.menu_pace);
            state.stage = next_stage;
            return report;
        }
        FileSelectStage::Menu(ref mut menu) => menu,
    };
    match menu.phase {
        MenuPhase::LoadEnding => load::end_load(menu),
        MenuPhase::Brightening => fade::brighten(menu, &mut state.screen, rules.menu_pace),
        MenuPhase::Choosing => choosing::choose(menu, input::actions(pressed), rules.helmet_turn),
        MenuPhase::Confirming { chosen, turn_left } => {
            confirming::turn(menu, chosen, turn_left, input::actions(pressed))
        }
        MenuPhase::Leaving => fade::dim(menu, &mut state.screen, rules.menu_pace),
        MenuPhase::Out(_) => FrameReport::NOTHING,
    }
}
