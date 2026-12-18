use super::{Fault, Screen, Sound, Stepped, finished};
use crate::production::scene_mode;
use scenes::menu::FrameEnd;
use scenes::title::Rules;
use scenes::title::TitleState;

pub(super) fn step(title: TitleState, work: FrameEnd, rules: Rules) -> Result<Stepped, Fault> {
    let report = scenes::title::end_frame(title, rules, &work).map_err(|_| Fault::TitleLeft)?;
    let finished = finished(work);
    Ok(Stepped {
        intro_picture: None,
        discovery: None,
        screen: Screen::Title(report.state),
        finished,
        drawn: finished,
        end: scene_mode::title_end(report.state.stage),
        sounds: report.tunes.into_iter().map(Sound::Music).collect(),
    })
}
