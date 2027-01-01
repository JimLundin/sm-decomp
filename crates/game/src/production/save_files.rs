use super::played::front_end::Cartridge;
use save_files::{
    BootReport, ChoiceProgress, ChoiceStage, LiveRun, MenuReport, ReadReceipt, Refusal,
    RunSnapshot, SaveCut, SaveFiles, StartData, StorageRules, WriteStage,
};
use types::file_select::Slot;
use types::save_files::ExploredCells;

use crate::exact::save_files::{BatteryImage, Original, Unencodable, writable};

#[must_use]
pub fn fresh_battery() -> BatteryImage {
    let mut image = BatteryImage::zeroed();
    image.as_mut_slice().fill(u8::MAX);
    image
}

#[derive(Clone, Copy, Debug)]
pub enum Input<'a> {
    Hold,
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

pub fn advance<R: StorageRules>(
    state: &mut Cartridge,
    rules: R,
    input: Input<'_>,
) -> Result<Receipt, Fault> {
    let mut owner = SaveFiles::new(rules, state.state.clone());
    let receipt = owned_receipt(&mut owner, input)?;
    if let Receipt::Choice(_) = &receipt {
        Original::selected(&mut state.original);
    }
    state.state.commit(owner.state);
    Ok(receipt)
}

fn owned_receipt<R: StorageRules>(
    owner: &mut SaveFiles<R>,
    input: Input<'_>,
) -> Result<Receipt, Fault> {
    Ok(match input {
        Input::Hold => Receipt::None,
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

fn write_file<R: StorageRules>(
    owner: &mut SaveFiles<R>,
    cut: SaveCut,
    live: LiveRun<'_>,
    stage: WriteStage,
) -> Result<Receipt, Fault> {
    writable(&live.snapshot.profile)?;
    owner.write_file(cut, live, stage)?;
    Ok(Receipt::None)
}

#[cfg(test)]
mod tests;
