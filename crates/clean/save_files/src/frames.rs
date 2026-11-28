//! When each save action happens. The screens report each frame of work as it went; the owner
//! decides which action, if any, that frame of work carries out (`MenuInspectsFiles`,
//! `ChoiceRecorded`, `SettingsFollowMenu`, `ArrivalSaves`).

use types::file_select::{LoadStep, Slot};
use types::options::Settings;

use crate::choice::{ChoiceStage, StartData};
use crate::files::{Refusal, SaveFiles};
use crate::format::SaveFormat;
use crate::menu::MenuReport;
use crate::write::{SaveCut, WriteStage};

/// Spec: `MenuInspectsFiles`. The load step at which file select's frame of work inspects the
/// three slots: step 3, its fourth frame of work.
const INSPECTING_STEP: LoadStep = LoadStep::Step3;

/// A frame of work of file select, as it reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileSelectFrame {
    /// The frame of work began with the menu loading, at this step.
    Loading(LoadStep),
    /// The frame of work began with the menu made ready, and the player chose this file in it,
    /// if any.
    Menu(Option<Slot>),
}

/// A frame of work of the flight to Ceres, as it reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightFrame {
    /// The flight goes on.
    Continues,
    /// Its last frame of work: it hands on to the arrival at Ceres.
    HandsOn,
}

/// A frame of work on the way from file select to Ceres, as the screen running it reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOfWork {
    /// File select's.
    FileSelect(FileSelectFrame),
    /// The options menu's, with the settings on after it.
    Options(Settings),
    /// The flight to Ceres'.
    Flight(FlightFrame),
    /// The arrival at Ceres'.
    Arrival,
}

/// What a frame of work did to the save files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveWork {
    /// Nothing.
    Nothing,
    /// Spec: `MenuInspectsFiles`. File select's load inspected the three slots.
    Inspected(MenuReport),
    /// Spec: `ChoiceRecorded`. The choice was recorded and its file loaded: the run is ready.
    Started(Box<StartData>),
    /// Spec: `SettingsFollowMenu`. The started run took the options menu's settings.
    SettingsFollowed,
    /// Spec: `ArrivalSaves`. The run was saved, payload then checks, for the arrival at Ceres.
    Saved,
}

impl<F: SaveFormat> SaveFiles<F> {
    /// Carry out what the save files do in this frame of work, from what its screen reports.
    ///
    /// # Errors
    ///
    /// The refusal of the action the frame of work carries out: `ActionPending` while a choice
    /// or write stands between its milestones, `MenuUninspected` for a choice before the menu's
    /// inspection, `NoActiveSlot` or `NoRunStarted` for a save with no file chosen or run
    /// started.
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

    /// Spec: `MenuInspectsFiles`. File select's load inspects the three slots as `MenuFiles`
    /// states in the frame of work that begins at step 3, before file select reads which slots
    /// hold a file at its end; at any other step it inspects nothing.
    fn loading_frame(&mut self, step: LoadStep) -> Result<SaveWork, Refusal> {
        if step == INSPECTING_STEP {
            self.menu_files().map(SaveWork::Inspected)
        } else {
            Ok(SaveWork::Nothing)
        }
    }

    /// Spec: `ChoiceRecorded`. The frame of work in which file select reports a file chosen
    /// records the choice (`SelectionWritten`), then loads the file (`ChoiceLoaded`), so its end
    /// has the active slot, the selection words and the ready run. With no file chosen, there is
    /// no choice.
    fn menu_frame(&mut self, chosen: Option<Slot>) -> Result<SaveWork, Refusal> {
        let Some(slot) = chosen else {
            return Ok(SaveWork::Nothing);
        };
        self.choose_file(slot, ChoiceStage::SelectionWritten)?;
        let start = self.continue_choice()?;
        Ok(SaveWork::Started(Box::new(start)))
    }

    /// Spec: `SettingsFollowMenu`. Each frame of work of the options menu leaves the started run
    /// with the menu's settings after it, Japanese text, weapon reset and moonwalk, so the next
    /// save holds them. With no run started, nothing changes.
    const fn options_frame(&mut self, settings: Settings) -> SaveWork {
        match &mut self.state.run {
            Some(run) => {
                run.profile.settings = settings;
                SaveWork::SettingsFollowed
            }
            None => SaveWork::Nothing,
        }
    }

    /// Spec: `ArrivalSaves`. The flight's frame of work that hands on to the arrival saves the
    /// started run as `WriteFile` states for the trip to Ceres: payload (`PayloadWritten`), then
    /// checks (`ChecksWritten`). The run's own map of Ceres stands as the live one. No frame of
    /// the arrival saves, so an arrival a file begins with saves nothing.
    fn arrival_save(&mut self) -> Result<SaveWork, Refusal> {
        let run = self.state.run.clone().ok_or(Refusal::NoRunStarted)?;
        let cut = SaveCut::CeresArrival;
        let live_map = &run.maps[cut.current_area()];
        self.write_file(cut, &run, live_map, WriteStage::ChecksWritten)?;
        Ok(SaveWork::Saved)
    }
}
