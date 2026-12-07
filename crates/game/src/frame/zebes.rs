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
    let held = (!cut.finished()).then(|| report::publish(state, scene));
    let advance = held
        .as_ref()
        .map_or(FrameAdvance::Finished, FrameAdvance::BorrowedLag);
    scenes::zebes::step(state, scene, rules, subtitles, advance)
}
