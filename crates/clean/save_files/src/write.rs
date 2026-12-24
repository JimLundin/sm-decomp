use crate::state::{
    CheckPair, Destination, EncodedRun, PendingAction, RestartPoint, RunSnapshot, SlotRecord,
    StoredArea,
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

impl SaveCut {
    fn capture(self, snapshot: &RunSnapshot, observed: Option<&ExploredCells>) -> RunSnapshot {
        let mut captured = snapshot.clone();
        if let Some(explored) = observed {
            captured.maps[self.current_area()] = explored.clone();
        }
        captured.restart = self.restart_point();
        captured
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
            .encode(&cut.capture(run.snapshot, Some(run.explored)));
        self.write_encoded(slot, payload, reached)
    }

    pub(crate) fn write_arrival(&mut self, reached: WriteStage) -> Result<(), Refusal> {
        let run = self.state.run.as_ref().ok_or(Refusal::NoRunStarted)?;
        let slot = self.write_slot()?;
        let payload = self
            .format
            .encode(&SaveCut::CeresArrival.capture(run, None));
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
        self.state.cartridge.slots[slot].payload = payload;
        self.state.pending = PendingAction::Write { slot, pair };
        match reached {
            WriteStage::PayloadWritten => Ok(()),
            WriteStage::ChecksWritten => self.continue_write(),
        }
    }

    pub fn continue_write(&mut self) -> Result<(), Refusal> {
        let PendingAction::Write { slot, pair } = self.state.pending else {
            return Err(Refusal::NothingToComplete);
        };
        self.state.cartridge.slots[slot].commit_checks(pair);
        self.state.pending = PendingAction::Idle;
        Ok(())
    }
}

impl SlotRecord {
    const fn commit_checks(&mut self, pair: CheckPair) {
        self.primary = pair;
        self.mirror = pair;
    }
}
