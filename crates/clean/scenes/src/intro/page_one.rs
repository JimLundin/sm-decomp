use crate::intro::state::{EyesScript, IntroStage, IntroState, PageScript, ScriptPlace};
use render::light::Progress;

use crate::intro::content::IntroContent;
use crate::intro::dissolve::DISSOLVE_FROM;
use crate::intro::fade::{SLOW_BRIGHTENS, light_fades};
use crate::intro::music::{Tune, tune_asked_to_follow};
use crate::intro::pages::{caret_at_home, place_page};
use crate::intro::report::{IntroEvent, IntroReport};
use crate::intro::scene::SETTLED_PICTURE_HEIGHT;
use crate::music::TrackReply;

pub fn page_one_is_made_ready(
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
    report.music.extend(tune_asked_to_follow(Tune::Pages));
}

pub const fn page_one_loads(state: &mut IntroState, track: TrackReply) {
    if matches!(track, TrackReply::NoneWaits) {
        state.stage = IntroStage::PageOneBrightens;
        state.fade = SLOW_BRIGHTENS.begins();
        place_page(state, PageScript::One);
    }
}

pub fn page_one_brightens(state: &mut IntroState) {
    if light_fades(state, SLOW_BRIGHTENS) == Progress::Done {
        state.stage = IntroStage::Text;
    }
}
