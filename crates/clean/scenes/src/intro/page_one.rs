use crate::intro::state::{EyesScript, IntroStage, IntroState, PageScript, ScriptPlace};
use render::light::Progress;

use crate::intro::content::IntroContent;
use crate::intro::dissolve::DISSOLVE_FROM;
use crate::intro::fade::{SLOW_BRIGHTENS, light_fades};
use crate::intro::pages::{caret_at_home, place_page};
use crate::intro::report::{IntroEvent, IntroReport};
use crate::intro::scene::SETTLED_PICTURE_HEIGHT;
use crate::music::AFTER_ITS_SET;
use sound::{MusicAdmission, MusicReply, MusicRequest, MusicSet, MusicTrack};

const PAGE_ONE_IS_MADE_READY: [MusicRequest; 2] = MusicRequest::set_then_track(
    MusicSet::INTRO_PAGES,
    MusicTrack::PAGES_THEME,
    AFTER_ITS_SET,
    MusicAdmission::KeepAtSeven,
);

pub(crate) fn page_one_is_made_ready(
    state: &mut IntroState,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    state.stage = IntroStage::PageOneLoads;
    report.events.push(IntroEvent::TextCleared);
    state.page = None;
    state.dissolve = DISSOLVE_FROM;
    state.height = SETTLED_PICTURE_HEIGHT;
    state.eyes = Some(ScriptPlace::start(EyesScript::Blinking));
    caret_at_home(state, content);
    report.music.push(MusicRequest::stop());
    report.music.extend(PAGE_ONE_IS_MADE_READY);
}

pub(crate) const fn page_one_loads(state: &mut IntroState, music: &MusicReply) {
    if !music.waiting.is_waiting() {
        state.stage = IntroStage::PageOneBrightens;
        state.fade = SLOW_BRIGHTENS.begins();
        place_page(state, PageScript::One);
    }
}

pub(crate) fn page_one_brightens(state: &mut IntroState) {
    if light_fades(state, SLOW_BRIGHTENS) == Progress::Done {
        state.stage = IntroStage::Text;
    }
}
