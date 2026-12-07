use render::light::{Level, ScreenLight};

use crate::boot::fade::LogoFade;
use crate::boot::frame::{DriverUpload, Outcome, PowerOnFrame};
use crate::boot::rules::Rules;
use crate::boot::state::{FinishedFrames, LogoHoldFrames, PowerOnStage, PowerOnState};
use crate::cut::CutEnd;

#[must_use]
pub const fn step(rules: Rules, state: PowerOnState, frame: PowerOnFrame) -> Outcome {
    let frames = frames_counted(state.frames, frame.work);
    let next = match (state.stage, frame.work) {
        (PowerOnStage::Settling, CutEnd::Finished) => return Outcome::TitleBegins,
        (
            PowerOnStage::Brightening
            | PowerOnStage::Held(_)
            | PowerOnStage::Dimming
            | PowerOnStage::Settling,
            CutEnd::Unfinished,
        ) => state,
        (PowerOnStage::BeforeLogo, CutEnd::Unfinished) => quiet_until_the_logo(frames),
        (PowerOnStage::BeforeLogo, CutEnd::Finished) => {
            LogoFade::Brightens.frame(rules, ScreenLight::BLACK, frames)
        }
        (PowerOnStage::Brightening, CutEnd::Finished) => {
            LogoFade::Brightens.frame(rules, state.screen, frames)
        }
        (PowerOnStage::Held(left), CutEnd::Finished) => logo_held(rules, left, frames),
        (PowerOnStage::Dimming, CutEnd::Finished) => {
            LogoFade::Dims.frame(rules, state.screen, frames)
        }
        (PowerOnStage::SoundLoading, CutEnd::Finished | CutEnd::Unfinished) => {
            sound_loads(frame.upload, frames)
        }
    };
    Outcome::PowerOn(next)
}

const fn frames_counted(frames: FinishedFrames, work: CutEnd) -> FinishedFrames {
    match work {
        CutEnd::Finished => FinishedFrames(frames.0.wrapping_add(1)),
        CutEnd::Unfinished => frames,
    }
}

const fn quiet_until_the_logo(frames: FinishedFrames) -> PowerOnState {
    PowerOnState {
        stage: PowerOnStage::BeforeLogo,
        screen: ScreenLight::Blank(Level::FULL),
        frames,
    }
}

const fn logo_held(rules: Rules, left: LogoHoldFrames, frames: FinishedFrames) -> PowerOnState {
    match left.0.checked_sub(1) {
        Some(still_left) => PowerOnState {
            stage: PowerOnStage::Held(LogoHoldFrames(still_left)),
            screen: ScreenLight::Lit(Level::FULL),
            frames,
        },
        None => LogoFade::Dims.frame(rules, ScreenLight::FULL, frames),
    }
}

const fn sound_loads(upload: DriverUpload, frames: FinishedFrames) -> PowerOnState {
    match upload {
        DriverUpload::Continuing => PowerOnState {
            stage: PowerOnStage::SoundLoading,
            screen: ScreenLight::Blank(Level::FULL),
            frames,
        },
        DriverUpload::Ended => PowerOnState {
            stage: PowerOnStage::Settling,
            screen: ScreenLight::Blank(Level::FULL),
            frames: FinishedFrames::ZERO,
        },
    }
}
