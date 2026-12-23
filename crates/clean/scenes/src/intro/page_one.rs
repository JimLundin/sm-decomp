use crate::intro::state::{EyesScript, IntroStage, IntroState, PageScript, ScriptPlace};
use render::light::Progress;

use crate::intro::content::IntroContent;
use crate::intro::dissolve::DISSOLVE_FROM;
use crate::intro::fade::{SLOW_BRIGHTENS, light_fades};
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

impl IntroState {
    pub(crate) fn page_one_is_made_ready(
        &mut self,
        content: &IntroContent,
        report: &mut IntroReport,
    ) {
        self.stage = IntroStage::PageOneLoads;
        report.events.push(IntroEvent::TextCleared);
        self.page = None;
        self.dissolve = DISSOLVE_FROM;
        self.height = SETTLED_PICTURE_HEIGHT;
        self.eyes = Some(ScriptPlace::start(EyesScript::Blinking));
        self.caret_at_home(content);
        report.music.push(MusicRequest::stop());
        report.music.extend(PAGE_ONE_IS_MADE_READY);
    }

    pub(crate) const fn page_one_loads(&mut self, music: &MusicReply) {
        if !music.waiting.is_waiting() {
            self.stage = IntroStage::PageOneBrightens;
            self.fade = SLOW_BRIGHTENS.begins();
            self.place_page(PageScript::One);
        }
    }

    pub(crate) fn page_one_brightens(&mut self) {
        if light_fades(self, SLOW_BRIGHTENS) == Progress::Done {
            self.stage = IntroStage::Text;
        }
    }
}
