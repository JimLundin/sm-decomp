use super::{Fault, Screen, Sound, Stepped, finished};
use crate::production::scene_mode;
use screens_title::Rules;
use types::FrameEnd;
use types::title::TitleState;

pub(super) fn step(title: TitleState, work: FrameEnd, rules: Rules) -> Result<Stepped, Fault> {
    let report = screens_title::end_frame(title, rules, &work).map_err(|_| Fault::TitleLeft)?;
    let finished = finished(work);
    Ok(Stepped {
        screen: Screen::Title(report.state),
        finished,
        drawn: finished,
        end: scene_mode::title_end(report.state.stage),
        sounds: report.tunes.into_iter().map(Sound::Title).collect(),
    })
}
