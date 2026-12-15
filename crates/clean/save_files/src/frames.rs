use types::file_select::{LoadStep, Slot};
use types::options::Settings;

use crate::choice::{ChoiceStage, StartData};
use crate::files::{Refusal, SaveFiles};
use crate::format::SaveFormat;
use crate::menu::MenuReport;
use crate::state::PendingAction;
use crate::write::{LiveRun, SaveCut, WriteStage};

const INSPECTING_STEP: LoadStep = LoadStep::Step3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileSelectFrame {
    Loading(LoadStep),
    Menu(Option<Slot>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightFrame {
    Continues,
    HandsOn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOfWork {
    FileSelect(FileSelectFrame),
    Options(Settings),
    Flight(FlightFrame),
    Arrival,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveWork {
    Nothing,
    Inspected(MenuReport),
    Started(Box<StartData>),
    SettingsFollowed,
    Saved,
}

impl<F: SaveFormat> SaveFiles<F> {
    pub fn frame_of_work(&mut self, frame: FrameOfWork) -> Result<SaveWork, Refusal> {
        match frame {
            FrameOfWork::FileSelect(FileSelectFrame::Loading(step)) => self.loading_frame(step),
            FrameOfWork::FileSelect(FileSelectFrame::Menu(chosen)) => self.menu_frame(chosen),
            FrameOfWork::Options(settings) => Ok(self.options_frame(settings)),
            FrameOfWork::Flight(FlightFrame::HandsOn) => self.arrival_save(),
            FrameOfWork::Flight(FlightFrame::Continues) | FrameOfWork::Arrival => {
                Ok(SaveWork::Nothing)
            }
        }
    }

    pub fn complete_pending(&mut self) -> Result<(), Refusal> {
        match self.state.pending {
            PendingAction::Idle => Ok(()),
            PendingAction::Choice(_) => self.continue_choice().map(drop),
            PendingAction::Write { .. } => self.continue_write(),
        }
    }

    fn loading_frame(&mut self, step: LoadStep) -> Result<SaveWork, Refusal> {
        if step == INSPECTING_STEP {
            self.menu_files().map(SaveWork::Inspected)
        } else {
            Ok(SaveWork::Nothing)
        }
    }

    fn menu_frame(&mut self, chosen: Option<Slot>) -> Result<SaveWork, Refusal> {
        let Some(slot) = chosen else {
            return Ok(SaveWork::Nothing);
        };
        self.choose_file(slot, ChoiceStage::SelectionWritten)?;
        let start = self.continue_choice()?;
        Ok(SaveWork::Started(Box::new(start)))
    }

    const fn options_frame(&mut self, settings: Settings) -> SaveWork {
        match &mut self.state.run {
            Some(run) => {
                run.profile.settings = settings;
                SaveWork::SettingsFollowed
            }
            None => SaveWork::Nothing,
        }
    }

    fn arrival_save(&mut self) -> Result<SaveWork, Refusal> {
        let run = self.state.run.clone().ok_or(Refusal::NoRunStarted)?;
        let cut = SaveCut::CeresArrival;
        let live_map = &run.maps[cut.current_area()];
        self.write_file(
            cut,
            LiveRun {
                snapshot: &run,
                explored: live_map,
            },
            WriteStage::ChecksWritten,
        )?;
        Ok(SaveWork::Saved)
    }
}
