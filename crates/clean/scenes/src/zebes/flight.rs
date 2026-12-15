use crate::zebes::content::{SubtitleChoice, ZebesScene};

use crate::hold::Rules;
use crate::zebes::report::{self, Requests, ZebesPublication, ZebesReport};
use crate::zebes::state::{ZebesStage, ZebesState};
use crate::zebes::{approach, caption, handoff, hold, reveal, slide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameAdvance<'a> {
    Finished {
        rules: Rules,
        subtitles: SubtitleChoice,
    },
    BorrowedLag(&'a ZebesPublication),
}

#[must_use]
pub fn step(state: &mut ZebesState, scene: &ZebesScene, advance: FrameAdvance<'_>) -> ZebesReport {
    match advance {
        FrameAdvance::Finished { rules, subtitles } => {
            let requests = finish_frame(state, scene, rules, subtitles);
            ZebesReport {
                picture: report::publish(state, scene),
                requests,
            }
        }
        FrameAdvance::BorrowedLag(picture) => ZebesReport {
            picture: picture.clone(),
            requests: Requests::NONE,
        },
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
