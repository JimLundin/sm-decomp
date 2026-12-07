use crate::intro::state::{Hold, IntroStage, IntroState, StageWait};
use crate::music::TrackReply;
use types::light::{FadeCount, Progress, ScreenLight};

use crate::intro::fade::{SLOW_BRIGHTENS, SLOW_DARKENS, light_fades};
use crate::intro::music::{
    MusicRequest, REQUEST_DELAY, Tune, tune_asked_for, tune_asked_to_follow,
};
use crate::intro::report::{Equipment, IntroEvent, IntroReport};
use crate::intro::scene::clear_scene;

const COUNT_AS_THE_INTRO_BEGINS: u16 = 3;
const AS_THE_INTRO_BEGINS: FadeCount = FadeCount::constant::<COUNT_AS_THE_INTRO_BEGINS>();

pub fn intro_begins(state: &mut IntroState, report: &mut IntroReport) {
    state.stage = IntroStage::OpeningLoads;
    clear_scene(state);
    state.wait = StageWait::ZERO;
    state.brightness = ScreenLight::BLACK;
    state.fade = AS_THE_INTRO_BEGINS;
    report.music.extend(tune_asked_for(Tune::OpeningFirst));
    report
        .events
        .push(IntroEvent::EquipmentSet(Equipment::LENT));
}

pub const fn opening_loads(state: &mut IntroState, track: TrackReply) {
    if matches!(track, TrackReply::NoneWaits) {
        state.stage = IntroStage::OpeningBrightens;
        state.fade = SLOW_BRIGHTENS.begins();
    }
}

pub fn opening_brightens(state: &mut IntroState) {
    if light_fades(state, SLOW_BRIGHTENS) == Progress::Done {
        state.stage = IntroStage::OpeningPause;
        state.wait = StageWait::BEFORE_FIRST_TUNE;
    }
}

pub fn opening_pause(state: &mut IntroState, report: &mut IntroReport) {
    if holds(state) == Hold::RanOut {
        state.stage = IntroStage::FirstTune;
        state.wait = StageWait::FIRST_TUNE;
        report.music.push(MusicRequest::Play {
            after: REQUEST_DELAY,
        });
    }
}

pub fn first_tune(state: &mut IntroState, report: &mut IntroReport) {
    if holds(state) == Hold::RanOut {
        state.stage = IntroStage::SecondTuneLoads;
        report
            .music
            .extend(tune_asked_to_follow(Tune::OpeningSecond));
    }
}

pub const fn second_tune_loads(state: &mut IntroState, track: TrackReply) {
    if matches!(track, TrackReply::NoneWaits) {
        state.stage = IntroStage::SecondTune;
        state.wait = StageWait::SECOND_TUNE;
    }
}

pub const fn second_tune(state: &mut IntroState) {
    if matches!(holds(state), Hold::RanOut) {
        state.stage = IntroStage::OpeningDarkens;
        state.fade = SLOW_DARKENS.begins();
    }
}

pub fn opening_darkens(state: &mut IntroState) {
    if light_fades(state, SLOW_DARKENS) == Progress::Done {
        state.stage = IntroStage::PageOneMadeReady;
    }
}

const fn holds(state: &mut IntroState) -> Hold {
    let (wait, hold) = state.wait.counted_down();
    state.wait = wait;
    hold
}
