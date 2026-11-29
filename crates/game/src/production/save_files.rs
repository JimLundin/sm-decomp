//! Production owns the cartridge and publishes its full image at each boundary.

use canonical::model::Pinned;
use save_files::{
    BootReport, ChoiceProgress, ChoiceStage, MenuReport, ReadReceipt, Refusal, SaveCut, SaveFiles,
    SaveFormat, StartData, WriteStage,
};
use serde::{Deserialize, Serialize};
use types::file_select::Slot;
use types::save_files::{
    BatteryImage, EncodedRun, ExploredCells, RunSnapshot, SaveFilesState, WorkingRun,
};

use crate::exact::save_files::{BootProgress, Format, Unencodable, writable};

/// Initialize the working owners at cold boot from the platform battery.
#[must_use]
pub fn power_on(format: &Format, image: &BatteryImage) -> SaveFilesState {
    let run = format.decode(&EncodedRun::zeroed());
    SaveFilesState::power_on(
        format.cartridge(image),
        WorkingRun {
            profile: run.profile,
            maps: run.maps,
        },
    )
}

/// The cartridge owner's input at a production cut.
#[derive(Clone, Copy)]
pub enum Input<'a> {
    /// Carry the image with no cartridge request.
    Hold,
    /// A physical diagnostic or initial erase is still in progress.
    InspectBoot(BootProgress),
    /// Inspect a single slot.
    Read(Slot),
    /// Boot's diagnostic has restored the cartridge and its file scan is complete.
    Boot,
    /// The menu inspects the three slots.
    Menu,
    /// The menu confirms a slot.
    Choose(Slot, ChoiceStage),
    /// The selected slot's load finishes.
    FinishChoice,
    /// A new save captures the current run and active grid.
    Write {
        /// The scene handoff making the request.
        cut: SaveCut,
        /// The run from its current owners.
        run: &'a RunSnapshot,
        /// The active explored grid.
        live_map: &'a ExploredCells,
        /// How far the save progressed before the cut.
        stage: WriteStage,
    },
    /// The previous save publishes both checks.
    FinishWrite,
}

/// The report of a completed request, alongside the complete image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Receipt {
    /// No report beyond the image.
    None,
    /// One file read.
    Read(Box<ReadReceipt>),
    /// Boot's file scan and demo count.
    Boot(BootReport),
    /// The menu's file scan and cursor.
    Menu(MenuReport),
    /// Progress of a selection.
    Choice(ChoiceProgress),
    /// The selected file's starting run.
    Start(Box<StartData>),
}

/// Full battery output and the current request's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// The image to publish to the platform.
    pub image: BatteryImage,
    /// The requested behaviour's output.
    pub receipt: Receipt,
}

/// Why the cartridge owner did not carry out a request. The State is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The model refused it.
    Refused(Refusal),
    /// The run to save binds a button the format has no word for, and the model's encoding
    /// can't refuse it.
    Unencodable(Unencodable),
}

impl From<Refusal> for Fault {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<Unencodable> for Fault {
    fn from(button: Unencodable) -> Self {
        Self::Unencodable(button)
    }
}

/// Run the selected cartridge operation and publish its complete image.
///
/// # Errors
/// Refused operations leave the input state intact.
pub fn advance(
    state: &mut SaveFilesState,
    format: &Format,
    input: Input<'_>,
) -> Result<Output, Fault> {
    let mut owner = SaveFiles::new(format.clone(), state.clone());
    let receipt = match input {
        Input::Hold => Receipt::None,
        Input::InspectBoot(progress) => {
            return Ok(Output {
                image: progress.image(format.image(&state.cartridge)),
                receipt: Receipt::None,
            });
        }
        Input::Read(slot) => Receipt::Read(Box::new(owner.read_slot(slot)?)),
        Input::Boot => Receipt::Boot(owner.boot_files()?),
        Input::Menu => Receipt::Menu(owner.menu_files()?),
        Input::Choose(slot, milestone) => Receipt::Choice(owner.choose_file(slot, milestone)?),
        Input::FinishChoice => Receipt::Start(Box::new(owner.continue_choice()?)),
        Input::Write {
            cut,
            run,
            live_map,
            stage,
        } => {
            writable(&run.profile)?;
            owner.write_file(cut, run, live_map, stage)?;
            Receipt::None
        }
        Input::FinishWrite => {
            owner.continue_write()?;
            Receipt::None
        }
    };
    let image = format.image(&owner.state.cartridge);
    *state = owner.state;
    Ok(Output { image, receipt })
}

/// Project a held or restored cartridge's battery image.
#[must_use]
pub fn image(format: &Format, state: &SaveFilesState) -> BatteryImage {
    format.image(&state.cartridge)
}

/// Retained production state for a cartridge, with the started run the clean State holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// The clean cartridge state.
    pub cartridge: SaveFilesState,
    /// File-select's initial cursor after the last completed inspection.
    pub menu_cursor: Option<Slot>,
}

impl State {
    /// At power-on a cartridge is present and no run is selected.
    #[must_use]
    pub const fn new(cartridge: SaveFilesState) -> Self {
        Self {
            cartridge,
            menu_cursor: None,
        }
    }

    pub(super) fn advance(&mut self, format: &Format, input: Input<'_>) -> Result<Output, Fault> {
        let output = advance(&mut self.cartridge, format, input)?;
        match &output.receipt {
            Receipt::Menu(report) => self.menu_cursor = Some(report.cursor),
            Receipt::Boot(_) => self.menu_cursor = None,
            Receipt::Start(_) | Receipt::Choice(_) | Receipt::None | Receipt::Read(_) => {}
        }
        Ok(output)
    }
}

pub(super) struct SaveFilesPin;

impl Pinned for SaveFilesPin {
    type State = Box<State>;
    const NAME: &'static str = "save-files-checkpoint-v1";
    // The declared-length vectors reject the shape tracer's one-element probe. The checkpoint
    // wire test pins the hash of representative encoded states, including both pending actions.
    const SHAPE: u64 = 0xE48E_89E0_9354_80F6;
}

#[cfg(test)]
mod tests;
