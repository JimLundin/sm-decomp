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

#[derive(Clone, Copy, Debug)]
pub enum Input<'a> {
    Hold,
    InspectBoot(BootProgress),
    Read(Slot),
    Boot,
    Menu,
    Choose(Slot, ChoiceStage),
    FinishChoice,
    Write {
        cut: SaveCut,
        run: &'a RunSnapshot,
        live_map: &'a ExploredCells,
        stage: WriteStage,
    },
    FinishWrite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Receipt {
    None,
    Read(Box<ReadReceipt>),
    Boot(BootReport),
    Menu(MenuReport),
    Choice(ChoiceProgress),
    Start(Box<StartData>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub image: BatteryImage,
    pub receipt: Receipt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Refused(Refusal),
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

#[must_use]
pub fn image(format: &Format, state: &SaveFilesState) -> BatteryImage {
    format.image(&state.cartridge)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub cartridge: SaveFilesState,
    pub menu_cursor: Option<Slot>,
}

impl State {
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

#[cfg(test)]
mod tests;
