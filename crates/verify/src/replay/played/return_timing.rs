use data::assets::world::doorways::RIDLEY_TO_ESCAPE_58;
use data::id::DoorwayId;
use oracle_record::FrameRecord;
use rooms::doors::{Doors, Passage, Phase};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ReturnTiming {
    awaiting_publication: bool,
}

pub(super) struct CutTiming {
    pub(super) ready: bool,
    pub(super) publishes: bool,
}

impl ReturnTiming {
    pub(super) fn cut(
        &mut self,
        door: Option<DoorwayId>,
        doors: Doors,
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

    pub(super) fn ready(
        &mut self,
        door: Option<DoorwayId>,
        doors: Doors,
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
