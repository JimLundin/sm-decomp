use crate::state::{
    CheckPair, EncodedRun, MenuInspection, RunSnapshot, SaveFilesState, WorkingRun,
};
use types::bounded::add_words;
use types::file_select::Slot;
use types::supplies::Stock;
use types::{Area, PlayTime, StationId};

use crate::files::{Refusal, SaveFiles};
use crate::format::SaveFormat;

pub const EMPTY_FILE_AREA: Area = Area::Crateria;
pub const EMPTY_FILE_STATION: StationId = StationId(0);

#[must_use]
pub fn integrity_pair(payload: &EncodedRun) -> CheckPair {
    let sum = payload
        .as_slice()
        .iter()
        .fold(0_u16, |sum, &word| add_words(sum, word).value.get());
    CheckPair {
        sum,
        complement: u16::MAX.strict_sub(sum),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadOutcome {
    Decoded(Box<RunSnapshot>),
    Empty { area: Area, station: StationId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadReceipt {
    pub slot: Slot,
    pub copied: EncodedRun,
    pub outcome: ReadOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileSummary {
    Empty,
    Present { energy: Stock, play_time: PlayTime },
}

impl ReadReceipt {
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        matches!(self.outcome, ReadOutcome::Decoded(_))
    }

    #[must_use]
    pub fn summary(&self) -> FileSummary {
        match &self.outcome {
            ReadOutcome::Decoded(run) => FileSummary::Present {
                energy: run.profile.energy,
                play_time: run.profile.play_time,
            },
            ReadOutcome::Empty { .. } => FileSummary::Empty,
        }
    }
}

impl SaveFilesState {
    pub(crate) fn keep_working(&mut self, run: &RunSnapshot) {
        self.working = WorkingRun {
            profile: run.profile.clone(),
            maps: run.maps.clone(),
        };
    }

    pub(crate) const fn note_menu(&mut self, menu: MenuInspection) {
        self.menu = menu;
    }
}

impl<F: SaveFormat> SaveFiles<F> {
    pub fn read_slot(&mut self, slot: Slot) -> Result<ReadReceipt, Refusal> {
        self.admit()?;
        Ok(self.read(slot))
    }

    pub(crate) fn read(&mut self, slot: Slot) -> ReadReceipt {
        let record = &mut self.state.cartridge.slots[slot];
        let expected = integrity_pair(&record.payload);
        let copied = record.payload.clone();
        let outcome = if record.primary == expected || record.mirror == expected {
            let run = self.format.decode(&copied);
            self.state.keep_working(&run);
            ReadOutcome::Decoded(Box::new(run))
        } else {
            record.store_payload(EncodedRun::zeroed());
            ReadOutcome::Empty {
                area: EMPTY_FILE_AREA,
                station: EMPTY_FILE_STATION,
            }
        };
        ReadReceipt {
            slot,
            copied,
            outcome,
        }
    }
}
