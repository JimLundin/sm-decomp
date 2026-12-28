use render::light::{Level, ScreenLight};
use types::Set;

use crate::cut::CutEnd;
use crate::timeline::{
    self, TimelineContinuation, TimelineLight, TimelineOpportunity, TimelinePhaseProgress,
    TimelinePosition, TimelineRow, TimelineState, TimelineWait, TimelineWork,
};

use super::frame::{DriverUpload, Outcome, PowerOnFrame};
use super::rules::Rules;
use super::state::{FinishedFrames, PowerOnState, SETTLING, SOUND_LOADING};

#[derive(Clone, Copy, PartialEq, Eq)]
enum BootWork {
    FirstLight,
    DriverEnded,
    Title,
}

#[must_use]
pub fn step(rules: Rules, state: PowerOnState, frame: PowerOnFrame) -> Outcome {
    let frames = if state.position == SETTLING {
        state.frames
    } else {
        frames_counted(state.frames, frame.work)
    };
    let signal = match frame.upload {
        DriverUpload::Ended => Some(BootWork::DriverEnded),
        DriverUpload::Continuing => None,
    };
    let report = timeline::advance(
        &rows(rules),
        TimelineState {
            position: state.position,
            display: TimelineLight::unpaced(state.screen),
        },
        TimelineOpportunity {
            work: frame.work,
            pressed: Set::default(),
            music: None,
            signal,
        },
        |_, display| display.await_logo(frame.work),
    );
    let screen = report.display.light;
    match report.position {
        TimelinePosition::At(position) => Outcome::PowerOn(PowerOnState {
            position,
            screen,
            frames: if state.position == SOUND_LOADING && position == SETTLING {
                FinishedFrames::ZERO
            } else {
                frames
            },
        }),
        TimelinePosition::HandOn(_) => Outcome::TitleBegins { screen, frames },
        TimelinePosition::Exhausted => Outcome::PowerOn(state),
    }
}

const fn rows(rules: Rules) -> [TimelineRow<BootWork>; 6] {
    [
        TimelineRow::Phase {
            when: TimelineWork::EveryCut,
            phase: BootWork::FirstLight,
            then: TimelineContinuation::Here,
        },
        TimelineRow::Fade(
            rules.logo_brightens(),
            TimelineContinuation::NextOpportunity,
        ),
        TimelineRow::Hold(rules.logo_hold()),
        TimelineRow::Fade(rules.logo_dims(), TimelineContinuation::NextOpportunity),
        TimelineRow::Wait {
            condition: TimelineWait::Signal {
                when: TimelineWork::EveryCut,
                signal: BootWork::DriverEnded,
                light: ScreenLight::Blank(Level::FULL),
            },
            then: TimelineContinuation::NextOpportunity,
        },
        TimelineRow::HandOn(BootWork::Title),
    ]
}

impl TimelineLight {
    const fn await_logo(&mut self, work: CutEnd) -> TimelinePhaseProgress {
        match work {
            CutEnd::Unfinished => {
                self.light = ScreenLight::Blank(Level::FULL);
                TimelinePhaseProgress::Going
            }
            CutEnd::Finished => {
                self.light = ScreenLight::BLACK;
                TimelinePhaseProgress::Done
            }
        }
    }
}

const fn frames_counted(frames: FinishedFrames, work: CutEnd) -> FinishedFrames {
    match work {
        CutEnd::Finished => {
            let FinishedFrames(count) = frames;
            let types::bounded::Sum { value, carry: _ } = types::bounded::add_words(count, 1);
            FinishedFrames(value.get())
        }
        CutEnd::Unfinished => frames,
    }
}
