use types::light::{Level, ScreenLight};

use crate::boot::fade::LogoFade;
use crate::boot::frame::{DriverUpload, FrameEnd, FrameWork, Outcome};
use crate::boot::rules::Rules;
use crate::boot::state::{FinishedFrames, HoldFrames, PowerOnStage, PowerOnState};

#[must_use]
pub const fn step(rules: Rules, state: PowerOnState, frame: FrameEnd) -> Outcome {
    let frames = frames_counted(state.frames, frame.work);
    let next = match (state.stage, frame.work) {
        (PowerOnStage::Settling, FrameWork::Finished) => return Outcome::TitleBegins,
        (
            PowerOnStage::Brightening
            | PowerOnStage::Held(_)
            | PowerOnStage::Dimming
            | PowerOnStage::Settling,
            FrameWork::Unfinished,
        ) => state,
        (PowerOnStage::BeforeLogo, FrameWork::Unfinished) => quiet_until_the_logo(frames),
        (PowerOnStage::BeforeLogo, FrameWork::Finished) => {
            LogoFade::Brightens.frame(rules, ScreenLight::BLACK, frames)
        }
        (PowerOnStage::Brightening, FrameWork::Finished) => {
            LogoFade::Brightens.frame(rules, state.screen, frames)
        }
        (PowerOnStage::Held(left), FrameWork::Finished) => logo_held(rules, left, frames),
        (PowerOnStage::Dimming, FrameWork::Finished) => {
            LogoFade::Dims.frame(rules, state.screen, frames)
        }
        (PowerOnStage::SoundLoading, FrameWork::Finished | FrameWork::Unfinished) => {
            sound_loads(frame.upload, frames)
        }
    };
    Outcome::PowerOn(next)
}

const fn frames_counted(frames: FinishedFrames, work: FrameWork) -> FinishedFrames {
    match work {
        FrameWork::Finished => FinishedFrames(frames.0.wrapping_add(1)),
        FrameWork::Unfinished => frames,
    }
}

const fn quiet_until_the_logo(frames: FinishedFrames) -> PowerOnState {
    PowerOnState {
        stage: PowerOnStage::BeforeLogo,
        screen: ScreenLight::Blank(Level::FULL),
        frames,
    }
}

const fn logo_held(rules: Rules, left: HoldFrames, frames: FinishedFrames) -> PowerOnState {
    match left.0.checked_sub(1) {
        Some(still_left) => PowerOnState {
            stage: PowerOnStage::Held(HoldFrames(still_left)),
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
