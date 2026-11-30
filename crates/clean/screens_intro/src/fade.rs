use types::intro::{Blanking, Brightness, BrightnessLevel, FadeFrames, IntroStage, IntroState};

use crate::report::{Equipment, IntroEvent, Report};
use crate::rules::Rules;
use crate::scene::clear_scene;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeWay {
    Brightens,
    Darkens,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fading {
    Going,
    Done,
}

pub fn slow_fade(state: &mut IntroState, way: FadeWay) -> Fading {
    if state.fade.frames() > 1 {
        state.fade = state.fade.fewer().unwrap_or(FadeFrames::ZERO);
        return Fading::Going;
    }
    let was = state.brightness;
    let (now, end) = match way {
        FadeWay::Brightens => (brightened(was), BrightnessLevel::FULL),
        FadeWay::Darkens => (darkened(was), BrightnessLevel::BLACK),
    };
    state.brightness = now;
    if now.level != end {
        state.fade = FadeFrames::SLOW_FADE_PACE;
        return Fading::Going;
    }
    state.fade = if way == FadeWay::Darkens && was.level == BrightnessLevel::BLACK {
        count_left_at_black(state.fade)
    } else {
        FadeFrames::ZERO
    };
    Fading::Done
}

fn count_left_at_black(count: FadeFrames) -> FadeFrames {
    count.fewer().unwrap_or(FadeFrames::SLOW_COUNT_BELOW_ZERO)
}

const fn brightened(brightness: Brightness) -> Brightness {
    Brightness {
        level: brightness.level.brighter(),
        blanking: Blanking::Shown,
    }
}

pub fn picture_darkens(state: &mut IntroState, rules: Rules) {
    if let Some(fewer) = state.fade.fewer() {
        state.fade = fewer;
    } else {
        state.fade = rules.rhythm;
        state.brightness = darkened(state.brightness);
    }
}

fn darkened(brightness: Brightness) -> Brightness {
    let darker = brightness.level.darker();
    if brightness.level == BrightnessLevel::BLACK {
        brightness
    } else if darker == BrightnessLevel::BLACK {
        Brightness::BLANKED
    } else {
        Brightness {
            level: darker,
            blanking: Blanking::Shown,
        }
    }
}

pub fn intro_ends(state: &mut IntroState, report: &mut Report) {
    if state.brightness != Brightness::BLANKED {
        return;
    }
    state.stage = IntroStage::Done;
    clear_scene(state);
    state.fade = FadeFrames::ZERO;
    report
        .events
        .push(IntroEvent::EquipmentSet(Equipment::RETURNED));
}
