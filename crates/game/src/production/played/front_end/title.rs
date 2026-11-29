//! The title (screens-title), from the game's settling until file select begins.

use super::{Fault, Screen, Sound, Stepped, finished};
use screens_title::Rules;
use types::FrameEnd;
use types::title::TitleState;

/// One frame end of the title. Each finished frame of work drew the random number as it began.
pub(super) fn step(title: TitleState, work: FrameEnd, rules: Rules) -> Result<Stepped, Fault> {
    let report = screens_title::end_frame(title, rules, &work).map_err(|_| Fault::TitleLeft)?;
    let finished = finished(work);
    Ok(Stepped {
        screen: Screen::Title(report.state),
        finished,
        drawn: finished,
        sounds: report.tunes.into_iter().map(Sound::Title).collect(),
    })
}
