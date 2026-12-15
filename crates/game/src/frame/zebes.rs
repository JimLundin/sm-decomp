use scenes::zebes::content::{SubtitleChoice, ZebesScene};
use scenes::zebes::{FrameAdvance, Rules, ZebesReport, ZebesState, report};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Finished,
    BorrowedLag,
}

impl Cut {
    pub(crate) const fn finished(self) -> bool {
        matches!(self, Self::Finished)
    }
}

pub fn step(
    state: &mut ZebesState,
    scene: &ZebesScene,
    rules: Rules,
    subtitles: SubtitleChoice,
    cut: Cut,
) -> ZebesReport {
    let held;
    let advance = match cut {
        Cut::Finished => FrameAdvance::Finished { rules, subtitles },
        Cut::BorrowedLag => {
            held = report::publish(state, scene);
            FrameAdvance::BorrowedLag(&held)
        }
    };
    scenes::zebes::step(state, scene, advance)
}
