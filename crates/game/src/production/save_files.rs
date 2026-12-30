use ::save_files::{BatteryImage, EncodedRun, RunSnapshot, SaveFilesState, WorkingRun};
use save_files::{
    BootReport, ChoiceProgress, ChoiceStage, LiveRun, MenuReport, ReadReceipt, Refusal, SaveCut,
    SaveFiles, SaveFormat, StartData, WriteStage,
};
use serde::{Deserialize, Serialize};
use types::file_select::Slot;
use types::save_files::ExploredCells;

use crate::exact::save_files::{BootProgress, Format, Unencodable, writable};

#[must_use]
pub fn fresh_battery() -> BatteryImage {
    let mut image = BatteryImage::zeroed();
    image.as_mut_slice().fill(u8::MAX);
    image
}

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
    match input {
        Input::InspectBoot(progress) => Ok(Output {
            image: progress.image(format.image(&state.cartridge)),
            receipt: Receipt::None,
        }),
        Input::Hold
        | Input::Read(_)
        | Input::Boot
        | Input::Menu
        | Input::Choose(..)
        | Input::FinishChoice
        | Input::Write { .. }
        | Input::FinishWrite => committed(state, format, input),
    }
}

fn committed(
    state: &mut SaveFilesState,
    format: &Format,
    input: Input<'_>,
) -> Result<Output, Fault> {
    let mut owner = SaveFiles::new(format.clone(), state.clone());
    let receipt = owned_receipt(&mut owner, input)?;
    let image = format.image(&owner.state.cartridge);
    state.commit(owner.state);
    Ok(Output { image, receipt })
}

fn owned_receipt(owner: &mut SaveFiles<Format>, input: Input<'_>) -> Result<Receipt, Fault> {
    Ok(match input {
        Input::Hold | Input::InspectBoot(_) => Receipt::None,
        Input::Read(slot) => Receipt::Read(Box::new(owner.read_slot(slot)?)),
        Input::Boot => Receipt::Boot(owner.boot_files()?),
        Input::Menu => Receipt::Menu(owner.menu_files()?),
        Input::Choose(slot, milestone) => Receipt::Choice(owner.choose_file(slot, milestone)?),
        Input::FinishChoice => Receipt::Start(Box::new(owner.continue_choice()?)),
        Input::Write {
            cut,
            run: snapshot,
            live_map: explored,
            stage,
        } => write_file(owner, cut, LiveRun { snapshot, explored }, stage)?,
        Input::FinishWrite => {
            owner.continue_write()?;
            Receipt::None
        }
    })
}

fn write_file(
    owner: &mut SaveFiles<Format>,
    cut: SaveCut,
    live: LiveRun<'_>,
    stage: WriteStage,
) -> Result<Receipt, Fault> {
    writable(&live.snapshot.profile)?;
    owner.write_file(cut, live, stage)?;
    Ok(Receipt::None)
}

#[must_use]
pub fn image(format: &Format, state: &SaveFilesState) -> BatteryImage {
    format.image(&state.cartridge)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub cartridge: SaveFilesState,
}

impl State {
    #[must_use]
    pub const fn new(cartridge: SaveFilesState) -> Self {
        Self { cartridge }
    }
}

#[cfg(test)]
mod tests;
