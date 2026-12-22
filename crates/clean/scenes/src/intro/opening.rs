use crate::intro::state::{Hold, IntroStage, IntroState, StageWait};
use crate::music::AFTER_ITS_SET;
use render::light::{FadeCount, Progress, ScreenLight};
use sound::{MusicAdmission, MusicChange, MusicReply, MusicRequest, MusicSet, MusicTrack};

use crate::intro::fade::{SLOW_BRIGHTENS, SLOW_DARKENS, light_fades};
use crate::intro::report::{IntroEvent, IntroReport, LENT_EQUIPMENT};
use crate::intro::scene::clear_scene;

const COUNT_AS_THE_INTRO_BEGINS: u16 = 3;
const AS_THE_INTRO_BEGINS: FadeCount = FadeCount::constant::<COUNT_AS_THE_INTRO_BEGINS>();

const INTRO_BEGINS: [MusicRequest; 2] = [
    MusicRequest::stop(),
    MusicRequest::usual(MusicChange::Set(MusicSet::OPENING_FIRST)),
];

const OPENING_PAUSE_ENDS: MusicRequest =
    MusicRequest::usual(MusicChange::Track(MusicTrack::CAPTIVITY));

const SECOND_TUNE: [MusicRequest; 2] = MusicRequest::set_then_track(
    MusicSet::OPENING_SECOND,
    MusicTrack::GALAXY_AT_PEACE,
    AFTER_ITS_SET,
    MusicAdmission::KeepAtSeven,
);

pub(crate) fn intro_begins(state: &mut IntroState, report: &mut IntroReport) {
    state.stage = IntroStage::OpeningLoads;
    clear_scene(state);
    state.wait = StageWait::ZERO;
    state.brightness = ScreenLight::BLACK;
    state.fade = AS_THE_INTRO_BEGINS;
    report.music.extend(INTRO_BEGINS);
    report.events.push(IntroEvent::EquipmentSet(LENT_EQUIPMENT));
}

pub(crate) const fn opening_loads(state: &mut IntroState, music: &MusicReply) {
    if !music.waiting.is_waiting() {
        state.stage = IntroStage::OpeningBrightens;
        state.fade = SLOW_BRIGHTENS.begins();
    }
}

pub(crate) fn opening_brightens(state: &mut IntroState) {
    if light_fades(state, SLOW_BRIGHTENS) == Progress::Done {
        state.stage = IntroStage::OpeningPause;
        state.wait = StageWait::BEFORE_FIRST_TUNE;
    }
}

pub(crate) fn opening_pause(state: &mut IntroState, report: &mut IntroReport) {
    if holds(state) == Hold::RanOut {
        state.stage = IntroStage::FirstTune;
        state.wait = StageWait::FIRST_TUNE;
        report.music.push(OPENING_PAUSE_ENDS);
    }
}

pub(crate) fn first_tune(state: &mut IntroState, report: &mut IntroReport) {
    if holds(state) == Hold::RanOut {
        state.stage = IntroStage::SecondTuneLoads;
        report.music.push(MusicRequest::stop());
        report.music.extend(SECOND_TUNE);
    }
}

pub(crate) const fn second_tune_loads(state: &mut IntroState, music: &MusicReply) {
    if !music.waiting.is_waiting() {
        state.stage = IntroStage::SecondTune;
        state.wait = StageWait::SECOND_TUNE;
    }
}

pub(crate) const fn second_tune(state: &mut IntroState) {
    if matches!(holds(state), Hold::RanOut) {
        state.stage = IntroStage::OpeningDarkens;
        state.fade = SLOW_DARKENS.begins();
    }
}

pub(crate) fn opening_darkens(state: &mut IntroState) {
    if light_fades(state, SLOW_DARKENS) == Progress::Done {
        state.stage = IntroStage::PageOneMadeReady;
    }
}

const fn holds(state: &mut IntroState) -> Hold {
    let (wait, hold) = state.wait.counted_down();
    state.wait = wait;
    hold
}
