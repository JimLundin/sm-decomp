use scenes::zebes::content::{SubtitleChoice, ZebesScene};
use scenes::zebes::{FrameAdvance, Rules, ZebesReport, ZebesState, report};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Finished,
    BorrowedLag,
}

impl Cut {
    pub(crate) const fn is_finished(self) -> bool {
        matches!(self, Self::Finished)
    }

    pub(crate) const fn finished_frames(self) -> u8 {
        match self {
            Self::Finished => 1,
            Self::BorrowedLag => 0,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Presentation {
    pub rules: Rules,
    pub subtitles: SubtitleChoice,
}

pub(crate) fn step(
    state: &mut ZebesState,
    scene: &ZebesScene,
    presentation: Presentation,
    cut: Cut,
) -> ZebesReport {
    let Presentation { rules, subtitles } = presentation;
    match cut {
        Cut::Finished => {
            scenes::zebes::step(state, scene, FrameAdvance::Finished { rules, subtitles })
        }
        Cut::BorrowedLag => {
            let held = report::publish(state, scene);
            scenes::zebes::step(state, scene, FrameAdvance::BorrowedLag(&held))
        }
    }
}
