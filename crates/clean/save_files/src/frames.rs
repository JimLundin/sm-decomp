use types::file_select::{LoadStep, Slot};
use types::options::Settings;

use crate::choice::{ChoiceProgress, ChoiceStage, StartData};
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

/// The progress reported for cartridge work at the frame boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveFrameEnd {
    FirstMilestone,
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveWork {
    Nothing,
    Inspected(MenuReport),
    SelectionWritten,
    Started(Box<StartData>),
    SettingsFollowed,
    PayloadWritten,
    Saved,
}

impl<F: SaveFormat> SaveFiles<F> {
    pub fn frame_of_work(&mut self, frame: FrameOfWork) -> Result<SaveWork, Refusal> {
        self.run_frame(frame, SaveFrameEnd::Finished)
    }

    pub fn end_frame(
        &mut self,
        frame: FrameOfWork,
        end: SaveFrameEnd,
    ) -> Result<SaveWork, Refusal> {
        if self.state.pending == PendingAction::Idle {
            return self.run_frame(frame, end);
        }
        if end == SaveFrameEnd::Finished {
            self.complete_pending()?;
        }
        Ok(SaveWork::Nothing)
    }

    fn run_frame(&mut self, frame: FrameOfWork, end: SaveFrameEnd) -> Result<SaveWork, Refusal> {
        match frame {
            FrameOfWork::FileSelect(FileSelectFrame::Loading(step)) => {
                self.loading_frame(step, end)
            }
            FrameOfWork::FileSelect(FileSelectFrame::Menu(chosen)) => self.menu_frame(chosen, end),
            FrameOfWork::Options(settings) => self.options_frame(settings, end),
            FrameOfWork::Flight(FlightFrame::HandsOn) => self.arrival_save(end),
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

    fn loading_frame(&mut self, step: LoadStep, end: SaveFrameEnd) -> Result<SaveWork, Refusal> {
        match (step, end) {
            (INSPECTING_STEP, SaveFrameEnd::Finished) => self.menu_files().map(SaveWork::Inspected),
            (INSPECTING_STEP, SaveFrameEnd::FirstMilestone) => Err(Refusal::UnfinishedFrame),
            _ => Ok(SaveWork::Nothing),
        }
    }

    fn menu_frame(&mut self, chosen: Option<Slot>, end: SaveFrameEnd) -> Result<SaveWork, Refusal> {
        let Some(slot) = chosen else {
            return Ok(SaveWork::Nothing);
        };
        let stage = match end {
            SaveFrameEnd::FirstMilestone => ChoiceStage::SelectionWritten,
            SaveFrameEnd::Finished => ChoiceStage::ChoiceLoaded,
        };
        self.choose_file(slot, stage)
            .map(|progress| match progress {
                ChoiceProgress::SelectionWritten => SaveWork::SelectionWritten,
                ChoiceProgress::Loaded(start) => SaveWork::Started(start),
            })
    }

    const fn options_frame(
        &mut self,
        settings: Settings,
        end: SaveFrameEnd,
    ) -> Result<SaveWork, Refusal> {
        match (&mut self.state.run, end) {
            (Some(run), SaveFrameEnd::Finished) => {
                run.profile.settings = settings;
                Ok(SaveWork::SettingsFollowed)
            }
            (Some(_), SaveFrameEnd::FirstMilestone) => Err(Refusal::UnfinishedFrame),
            (None, _) => Ok(SaveWork::Nothing),
        }
    }

    fn arrival_save(&mut self, end: SaveFrameEnd) -> Result<SaveWork, Refusal> {
        let run = self.state.run.clone().ok_or(Refusal::NoRunStarted)?;
        let cut = SaveCut::CeresArrival;
        let live_map = &run.maps[cut.current_area()];
        let (stage, work) = match end {
            SaveFrameEnd::FirstMilestone => (WriteStage::PayloadWritten, SaveWork::PayloadWritten),
            SaveFrameEnd::Finished => (WriteStage::ChecksWritten, SaveWork::Saved),
        };
        self.write_file(
            cut,
            LiveRun {
                snapshot: &run,
                explored: live_map,
            },
            stage,
        )?;
        Ok(work)
    }
}
