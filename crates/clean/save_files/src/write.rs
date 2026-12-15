use crate::state::{Destination, PendingAction, RestartPoint, RunSnapshot, StoredArea};
use serde::{Deserialize, Serialize};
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
    pub(crate) const fn current_area(self) -> Area {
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

impl LiveRun<'_> {
    fn capture(self, cut: SaveCut) -> RunSnapshot {
        let mut captured = self.snapshot.clone();
        captured.maps[cut.current_area()] = self.explored.clone();
        captured.restart = cut.restart_point();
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
        self.admit()?;
        let slot = self.state.active.ok_or(Refusal::NoActiveSlot)?;
        let payload = self.format.encode(&run.capture(cut));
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
        let record = &mut self.state.cartridge.slots[slot];
        record.primary = pair;
        record.mirror = pair;
        self.state.pending = PendingAction::Idle;
        Ok(())
    }
}
