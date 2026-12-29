use crate::zebes::content::{SubtitleChoice, ZebesScene};

use crate::hold::Rules;
use crate::zebes::hold;
use crate::zebes::report::{self, Requests, ZebesPublication, ZebesReport};
use crate::zebes::state::{ZebesStage, ZebesState};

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
            let requests = state.finish_frame(scene, rules, subtitles);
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

impl ZebesState {
    fn finish_frame(
        &mut self,
        scene: &ZebesScene,
        rules: Rules,
        subtitles: SubtitleChoice,
    ) -> Requests {
        match self.stage {
            ZebesStage::Pending => self.begin_reveal(scene),
            ZebesStage::Revealing { fade, beat } => {
                self.reveal(scene, fade, beat);
                Requests::NONE
            }
            ZebesStage::Caption { age } => self.name_planet(scene, subtitles, age),
            ZebesStage::Rightward => {
                self.fly_rightward();
                Requests::NONE
            }
            ZebesStage::Banking => {
                self.bank();
                Requests::NONE
            }
            ZebesStage::Leftward => {
                self.fly_leftward(rules);
                Requests::NONE
            }
            ZebesStage::Still { hold } => {
                self.stage = hold::hold(hold);
                Requests::NONE
            }
            ZebesStage::Sliding => {
                self.slide(scene);
                Requests::NONE
            }
            ZebesStage::Leaving => self.leave(),
            ZebesStage::Complete => Requests::NONE,
        }
    }
}
