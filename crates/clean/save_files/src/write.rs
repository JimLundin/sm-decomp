use crate::state::{
    CheckPair, Destination, EncodedRun, PendingAction, RestartPoint, RunSnapshot, SaveFilesState,
    SlotRecord, StoredArea,
};
use serde::{Deserialize, Serialize};
use types::file_select::Slot;
use types::save_files::ExploredCells;
use types::{Area, StationId};

use crate::files::{Refusal, SaveFiles};
use crate::format::SaveFormat;
use crate::read::integrity_pair;

const ARRIVAL_STATION: StationId = StationId(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SaveCut {
    CeresArrival,
    CeresEscape { area: Area, station: StationId },
}

impl SaveCut {
    const fn current_area(self) -> Area {
        match self {
            Self::CeresArrival => Area::Ceres,
            Self::CeresEscape { area, .. } => area,
        }
    }

    const fn restart_point(self) -> RestartPoint {
        match self {
            Self::CeresArrival => RestartPoint {
                destination: Destination::CeresArrival,
                area: StoredArea::Known(Area::Ceres),
                station: ARRIVAL_STATION,
            },
            Self::CeresEscape { area, station } => RestartPoint {
                destination: Destination::ZebesFlight,
                area: StoredArea::Known(area),
                station,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WriteStage {
    PayloadWritten,
    ChecksWritten,
}

#[derive(Clone, Copy, Debug)]
pub struct LiveRun<'a> {
    pub snapshot: &'a RunSnapshot,
    pub explored: &'a ExploredCells,
}

fn observed_cells(
    area: Area,
    current: Area,
    cells: ExploredCells,
    explored: &ExploredCells,
) -> ExploredCells {
    if area == current {
        explored.clone()
    } else {
        cells
    }
}

impl SaveCut {
    fn capture(self, snapshot: &RunSnapshot, observed: Option<&ExploredCells>) -> RunSnapshot {
        let captured = snapshot.clone();
        let current = self.current_area();
        let maps = match observed {
            Some(explored) => captured
                .maps
                .map(|area, cells| observed_cells(area, current, cells, explored)),
            None => captured.maps,
        };
        RunSnapshot {
            maps,
            restart: self.restart_point(),
            ..captured
        }
    }
}

impl<F: SaveFormat> SaveFiles<F> {
    pub fn write_file(
        &mut self,
        cut: SaveCut,
        run: LiveRun<'_>,
        reached: WriteStage,
    ) -> Result<(), Refusal> {
        let slot = self.write_slot()?;
        let payload = self
            .format
            .encode(&cut.capture(run.snapshot, Some(run.explored)))
            .map_err(Refusal::UnencodableButton)?;
        self.write_encoded(slot, payload, reached)
    }

    pub(crate) fn write_arrival(&mut self, reached: WriteStage) -> Result<(), Refusal> {
        let run = self.state.run.as_ref().ok_or(Refusal::NoRunStarted)?;
        let slot = self.write_slot()?;
        let payload = self
            .format
            .encode(&SaveCut::CeresArrival.capture(run, None))
            .map_err(Refusal::UnencodableButton)?;
        self.write_encoded(slot, payload, reached)
    }

    fn write_slot(&self) -> Result<Slot, Refusal> {
        self.admit()?;
        self.state.active.ok_or(Refusal::NoActiveSlot)
    }

    fn write_encoded(
        &mut self,
        slot: Slot,
        payload: EncodedRun,
        reached: WriteStage,
    ) -> Result<(), Refusal> {
        let pair = integrity_pair(&payload);
        self.state.begin_write(slot, payload, pair);
        match reached {
            WriteStage::PayloadWritten => Ok(()),
            WriteStage::ChecksWritten => self.continue_write(),
        }
    }

    pub fn continue_write(&mut self) -> Result<(), Refusal> {
        let PendingAction::Write { slot, pair } = self.state.pending else {
            return Err(Refusal::NothingToComplete);
        };
        self.state.finish_write(slot, pair);
        Ok(())
    }
}

impl SaveFilesState {
    fn begin_write(&mut self, slot: Slot, payload: EncodedRun, pair: CheckPair) {
        self.cartridge.slots[slot].store_payload(payload);
        self.pending = PendingAction::Write { slot, pair };
    }

    fn finish_write(&mut self, slot: Slot, pair: CheckPair) {
        self.cartridge.slots[slot].commit_checks(pair);
        self.pending = PendingAction::Idle;
    }
}

impl SlotRecord {
    pub(crate) fn store_payload(&mut self, payload: EncodedRun) {
        self.payload = payload;
    }

    const fn commit_checks(&mut self, pair: CheckPair) {
        self.primary = pair;
        self.mirror = pair;
    }
}
