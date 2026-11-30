use types::intro::{Brightness, FadeFrames, Hold, IntroStage, IntroState, StageWait};

use crate::fade::{FadeWay, Fading, slow_fade};
use crate::music::{
    MusicRequest, REQUEST_DELAY, TrackReply, Tune, tune_asked_for, tune_asked_to_follow,
};
use crate::report::{Equipment, IntroEvent, Report};
use crate::scene::clear_scene;

pub fn intro_begins(state: &mut IntroState, report: &mut Report) {
    state.stage = IntroStage::OpeningLoads;
    clear_scene(state);
    state.wait = StageWait::ZERO;
    state.brightness = Brightness::BLANKED;
    state.fade = FadeFrames::AS_THE_INTRO_BEGINS;
    report.music.extend(tune_asked_for(Tune::OpeningFirst));
    report
        .events
        .push(IntroEvent::EquipmentSet(Equipment::LENT));
}

pub const fn opening_loads(state: &mut IntroState, track: TrackReply) {
    if matches!(track, TrackReply::NoneWaits) {
        state.stage = IntroStage::OpeningBrightens;
        state.fade = FadeFrames::SLOW_FADE_PACE;
    }
}

pub fn opening_brightens(state: &mut IntroState) {
    if slow_fade(state, FadeWay::Brightens) == Fading::Done {
        state.stage = IntroStage::OpeningPause;
        state.wait = StageWait::BEFORE_FIRST_TUNE;
    }
}

pub fn opening_pause(state: &mut IntroState, report: &mut Report) {
    if holds(state) == Hold::RanOut {
        state.stage = IntroStage::FirstTune;
        state.wait = StageWait::FIRST_TUNE;
        report.music.push(MusicRequest::Play {
            after: REQUEST_DELAY,
        });
    }
}

pub fn first_tune(state: &mut IntroState, report: &mut Report) {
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
        state.fade = FadeFrames::SLOW_FADE_PACE;
    }
}

pub fn opening_darkens(state: &mut IntroState) {
    if slow_fade(state, FadeWay::Darkens) == Fading::Done {
        state.stage = IntroStage::PageOneMadeReady;
    }
}

const fn holds(state: &mut IntroState) -> Hold {
    let (wait, hold) = state.wait.counted_down();
    state.wait = wait;
    hold
}
