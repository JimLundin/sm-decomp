use data::assets::world::doorways::RIDLEY_TO_ESCAPE_58;
use oracle_record::FrameRecord;
use rooms::doors::{ContentsProgress, Doors, Passage, Phase};
use types::DoorwayId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReturnTiming {
    awaiting_publication: bool,
}

pub(crate) struct CutTiming {
    pub(crate) ready: bool,
    pub(crate) publishes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContentsWork {
    pub(crate) progress: ContentsProgress,
    pub(crate) ready: bool,
}

impl CutTiming {
    pub(crate) fn contents_work(
        &self,
        fetching: bool,
        native: Option<ContentsWork>,
    ) -> ContentsWork {
        native.unwrap_or(ContentsWork {
            progress: ContentsProgress::BeforeSet,
            ready: self.ready || fetching,
        })
    }
}

const CONTENTS_ROW: &str = "chain-any-0005-E06B";

pub(crate) fn contents(row: &str, record: &FrameRecord) -> Option<ContentsWork> {
    if row != CONTENTS_ROW {
        return None;
    }
    let pc = record.nmi().map(|nmi| nmi.interrupted_pc);
    let progress = match pc {
        Some(0x00a0_8a83 | 0x00a0_8caa | 0x00a0_8cc1 | 0x00a0_8aad | 0x00a6_a11a) => {
            ContentsProgress::RoomSet
        }
        Some(0x0082_e06b | 0x0082_e510 | 0x0082_e526 | 0x0082_e529) => ContentsProgress::Population,
        _ => ContentsProgress::BeforeSet,
    };
    Some(ContentsWork {
        progress,
        ready: matches!(pc, Some(0x0082_e526 | 0x0082_e529)),
    })
}

impl ReturnTiming {
    pub(crate) fn cut(
        &mut self,
        door: Option<DoorwayId>,
        doors: &Doors,
        record: &FrameRecord,
    ) -> CutTiming {
        let publishes = super::finished(record);
        let ready = self.ready(
            door,
            doors,
            publishes,
            record.nmi().map(|nmi| nmi.interrupted_pc),
        );
        CutTiming { ready, publishes }
    }

    pub(crate) fn ready(
        &mut self,
        door: Option<DoorwayId>,
        doors: &Doors,
        published: bool,
        interrupted_pc: Option<u32>,
    ) -> bool {
        let darkening = door == Some(RIDLEY_TO_ESCAPE_58)
            && matches!(
                doors,
                Doors::Passing(Passage {
                    phase: Phase::Darkening(_),
                    ..
                })
            );
        let early = darkening
            && matches!(
                interrupted_pc,
                Some(0x0090_c5df | 0x0081_89af | 0x0081_8a2d | 0x00a0_8888 | 0x0080_9fa6)
            );
        let ready = !self.awaiting_publication && (published || early);
        self.awaiting_publication = !published && (self.awaiting_publication || ready);
        ready
    }
}

#[cfg(test)]
mod tests;
