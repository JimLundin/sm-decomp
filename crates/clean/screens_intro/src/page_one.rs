use types::intro::{EyesScript, FadeFrames, IntroStage, IntroState, PageScript, ScriptPlace};

use crate::content::IntroContent;
use crate::dissolve::DISSOLVE_FROM;
use crate::fade::{FadeWay, Fading, slow_fade};
use crate::music::{TrackReply, Tune, tune_asked_to_follow};
use crate::pages::{caret_at_home, place_page};
use crate::report::{IntroEvent, Report};
use crate::scene::SETTLED_PICTURE_HEIGHT;

pub fn page_one_is_made_ready(state: &mut IntroState, content: &IntroContent, report: &mut Report) {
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
        state.fade = FadeFrames::SLOW_FADE_PACE;
        place_page(state, PageScript::One);
    }
}

pub fn page_one_brightens(state: &mut IntroState) {
    if slow_fade(state, FadeWay::Brightens) == Fading::Done {
        state.stage = IntroStage::Text;
    }
}
