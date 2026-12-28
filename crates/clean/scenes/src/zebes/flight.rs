use crate::zebes::content::{SubtitleChoice, ZebesScene};

use crate::hold::Rules;
use crate::zebes::report::{self, Requests, ZebesPublication, ZebesReport};
use crate::zebes::state::{ZebesStage, ZebesState};
use crate::zebes::{hold, reveal, slide};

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
        ZebesStage::Pending => reveal::begin_reveal(state, scene),
        ZebesStage::Revealing { fade, beat } => {
            reveal::reveal(state, scene, fade, beat);
            Requests::NONE
        }
        ZebesStage::Caption { age } => state.name_planet(scene, subtitles, age),
        ZebesStage::Rightward => {
            state.fly_rightward();
            Requests::NONE
        }
        ZebesStage::Banking => {
            state.bank();
            Requests::NONE
        }
        ZebesStage::Leftward => {
            state.fly_leftward(rules);
            Requests::NONE
        }
        ZebesStage::Still { hold } => {
            state.stage = hold::hold(hold);
            Requests::NONE
        }
        ZebesStage::Sliding => {
            slide::slide(state, scene);
            Requests::NONE
        }
        ZebesStage::Leaving => state.leave(),
        ZebesStage::Complete => Requests::NONE,
    }
}
