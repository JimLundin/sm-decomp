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

impl IntroState {
    pub(crate) fn intro_begins(&mut self, report: &mut IntroReport) {
        self.stage = IntroStage::OpeningLoads;
        clear_scene(self);
        self.wait = StageWait::ZERO;
        self.brightness = ScreenLight::BLACK;
        self.fade = AS_THE_INTRO_BEGINS;
        report.music.extend(INTRO_BEGINS);
        report.events.push(IntroEvent::EquipmentSet(LENT_EQUIPMENT));
    }

    pub(crate) const fn opening_loads(&mut self, music: &MusicReply) {
        if !music.waiting.is_waiting() {
            self.stage = IntroStage::OpeningBrightens;
            self.fade = SLOW_BRIGHTENS.begins();
        }
    }

    pub(crate) fn opening_brightens(&mut self) {
        if light_fades(self, SLOW_BRIGHTENS) == Progress::Done {
            self.stage = IntroStage::OpeningPause;
            self.wait = StageWait::BEFORE_FIRST_TUNE;
        }
    }

    pub(crate) fn opening_pause(&mut self, report: &mut IntroReport) {
        if self.holds() == Hold::RanOut {
            self.stage = IntroStage::FirstTune;
            self.wait = StageWait::FIRST_TUNE;
            report.music.push(OPENING_PAUSE_ENDS);
        }
    }

    pub(crate) fn first_tune(&mut self, report: &mut IntroReport) {
        if self.holds() == Hold::RanOut {
            self.stage = IntroStage::SecondTuneLoads;
            report.music.push(MusicRequest::stop());
            report.music.extend(SECOND_TUNE);
        }
    }

    pub(crate) const fn second_tune_loads(&mut self, music: &MusicReply) {
        if !music.waiting.is_waiting() {
            self.stage = IntroStage::SecondTune;
            self.wait = StageWait::SECOND_TUNE;
        }
    }

    pub(crate) const fn second_tune(&mut self) {
        if matches!(self.holds(), Hold::RanOut) {
            self.stage = IntroStage::OpeningDarkens;
            self.fade = SLOW_DARKENS.begins();
        }
    }

    pub(crate) fn opening_darkens(&mut self) {
        if light_fades(self, SLOW_DARKENS) == Progress::Done {
            self.stage = IntroStage::PageOneMadeReady;
        }
    }

    const fn holds(&mut self) -> Hold {
        let (wait, hold) = self.wait.counted_down();
        self.wait = wait;
        hold
    }
}
