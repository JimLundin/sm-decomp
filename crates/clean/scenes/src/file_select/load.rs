use crate::file_select::phase::MenuPhase;
use crate::file_select::state::{FileSelectStage, FileSelectState, MenuPace, MenuState};
use render::light::{Level, ScreenLight};
use types::file_select::LoadStep;

use crate::file_select::cursor;
use crate::file_select::input::SaveMemory;
use crate::file_select::report::{FileSelectReport, FrameOfWork};
use sound::{CueId, EffectOffer};

#[derive(Clone, Copy)]
enum LoadNext {
    Step(LoadStep),
    MenuReady,
}

struct LoadWork {
    next: LoadNext,
    screen: Option<ScreenLight>,
    sound: Option<EffectOffer>,
    frame: FrameOfWork,
}

const fn load_work(from: LoadStep) -> LoadWork {
    match from {
        LoadStep::Step0 => LoadWork {
            next: LoadNext::Step(LoadStep::Step1),
            screen: Some(ScreenLight::Blank(Level::BLACK)),
            sound: None,
            frame: FrameOfWork::GoesOn,
        },
        LoadStep::Step1 => LoadWork {
            next: LoadNext::Step(LoadStep::Step2),
            screen: None,
            sound: Some(EffectOffer::usual(CueId::ContactSilence)),
            frame: FrameOfWork::Ends,
        },
        LoadStep::Step2 => LoadWork {
            next: LoadNext::Step(LoadStep::Step3),
            screen: None,
            sound: None,
            frame: FrameOfWork::Ends,
        },
        LoadStep::Step3 => LoadWork {
            next: LoadNext::MenuReady,
            screen: Some(ScreenLight::Lit(Level::BLACK)),
            sound: None,
            frame: FrameOfWork::GoesOn,
        },
    }
}

impl FileSelectState {
    pub(crate) fn load_frame(
        &mut self,
        step: LoadStep,
        save: &impl SaveMemory,
        pace: MenuPace,
    ) -> FileSelectReport {
        let work = load_work(step);
        if let Some(shown) = work.screen {
            self.screen = shown;
        }
        let stage = match work.next {
            LoadNext::Step(next) => FileSelectStage::Loading(next),
            LoadNext::MenuReady => FileSelectStage::Menu(MenuState {
                phase: MenuPhase::LoadEnding,
                cursor: cursor::starting_item(save.last_chosen()),
                copy_and_clear: cursor::offer(save.files()),
                fade_wait: pace.restart(),
            }),
        };
        let report = FileSelectReport {
            sounds: work.sound.into_iter().collect(),
            frame: work.frame,
        };
        self.stage = stage;
        report
    }
}

impl MenuState {
    pub(crate) const fn end_load(&mut self) -> FileSelectReport {
        self.phase = MenuPhase::Brightening;
        FileSelectReport::NOTHING
    }
}
