use crate::file_select::phase::MenuPhase;
use crate::file_select::state::{FileSelectStage, MenuPace, MenuState};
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

pub(crate) fn load_frame(
    step: LoadStep,
    screen: &mut ScreenLight,
    save: &impl SaveMemory,
    pace: MenuPace,
) -> (FileSelectStage, FileSelectReport) {
    let work = load_work(step);
    if let Some(shown) = work.screen {
        *screen = shown;
    }
    let stage = match work.next {
        LoadNext::Step(next) => FileSelectStage::Loading(next),
        LoadNext::MenuReady => FileSelectStage::Menu(MenuState {
            phase: MenuPhase::LoadEnding,
            cursor: cursor::starting_item(save),
            copy_and_clear: cursor::offer(save),
            fade_wait: pace.restart(),
        }),
    };
    let report = FileSelectReport {
        sounds: work.sound.into_iter().collect(),
        frame: work.frame,
    };
    (stage, report)
}

pub(crate) const fn end_load(menu: &mut MenuState) -> FileSelectReport {
    menu.phase = MenuPhase::Brightening;
    FileSelectReport::NOTHING
}
