use types::zebes::{SubtitleChoice, ZebesScene, ZebesStage, ZebesState};

use crate::report::{self, FrameReport, Requests};
use crate::rules::Rules;
use crate::{approach, caption, handoff, hold, reveal, slide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameAdvance {
    Finished,
    BorrowedLag,
}

#[must_use]
pub fn step(
    state: &mut ZebesState,
    scene: &ZebesScene,
    rules: Rules,
    subtitles: SubtitleChoice,
    advance: FrameAdvance,
) -> FrameReport {
    let requests = match advance {
        FrameAdvance::Finished => finish_frame(state, scene, rules, subtitles),
        FrameAdvance::BorrowedLag => Requests::NONE,
    };
    FrameReport {
        picture: report::publish(state, scene),
        requests,
    }
}

fn finish_frame(
    state: &mut ZebesState,
    scene: &ZebesScene,
    rules: Rules,
    subtitles: SubtitleChoice,
) -> Requests {
    match state.stage {
        ZebesStage::Pending => return reveal::begin_reveal(state, scene),
        ZebesStage::Revealing { fade, beat } => reveal::reveal(state, scene, fade, beat),
        ZebesStage::Caption { age } => return caption::name_planet(state, scene, subtitles, age),
        ZebesStage::Rightward => approach::rightward(state),
        ZebesStage::Banking => approach::banking(state),
        ZebesStage::Leftward => approach::leftward(state, rules),
        ZebesStage::Still { hold } => state.stage = hold::hold(hold),
        ZebesStage::Sliding => slide::slide(state, scene),
        ZebesStage::Leaving => return handoff::leave(state),
        ZebesStage::Complete => {}
    }
    Requests::NONE
}
