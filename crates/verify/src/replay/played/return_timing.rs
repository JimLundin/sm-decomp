use data::assets::world::doorways::RIDLEY_TO_ESCAPE_58;
use oracle_record::FrameRecord;
use rooms::doors::{ContentsProgress, Doors, Passage, PassagePublication, PassageWork, Phase};
use types::DoorwayId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ReturnTiming {
    #[default]
    Available,
    AwaitingPublication,
}

#[derive(Clone, Copy)]
pub(crate) struct CutTiming {
    pub(crate) ready: PassageWork,
    pub(crate) publishes: PassagePublication,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContentsWork {
    pub(crate) progress: ContentsProgress,
    pub(crate) ready: PassageWork,
}

impl CutTiming {
    pub(crate) fn contents_work(
        self,
        fetching: PassageWork,
        native: Option<ContentsWork>,
    ) -> ContentsWork {
        native.unwrap_or(ContentsWork {
            progress: ContentsProgress::BeforeSet,
            ready: if self.ready == PassageWork::Ready {
                self.ready
            } else {
                fetching
            },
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
        ready: matches!(pc, Some(0x0082_e526 | 0x0082_e529)).into(),
    })
}

impl ReturnTiming {
    pub(crate) fn cut(
        &mut self,
        door: Option<DoorwayId>,
        doors: &Doors,
        record: &FrameRecord,
    ) -> CutTiming {
        self.at(
            door,
            doors,
            NativeCut {
                publication: super::finished(record).into(),
                interrupted_pc: record.nmi().map(|nmi| nmi.interrupted_pc),
            },
        )
    }

    fn at(&mut self, door: Option<DoorwayId>, doors: &Doors, cut: NativeCut) -> CutTiming {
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
                cut.interrupted_pc,
                Some(0x0090_c5df | 0x0081_89af | 0x0081_8a2d | 0x00a0_8888 | 0x0080_9fa6)
            );
        let publishes = cut.publication == PassagePublication::Publishes;
        let ready = *self == Self::Available && (publishes || early);
        if publishes {
            *self = Self::Available;
        } else if ready {
            *self = Self::AwaitingPublication;
        }
        CutTiming {
            ready: ready.into(),
            publishes: cut.publication,
        }
    }
}

#[derive(Clone, Copy)]
struct NativeCut {
    publication: PassagePublication,
    interrupted_pc: Option<u32>,
}

#[cfg(test)]
mod tests;
