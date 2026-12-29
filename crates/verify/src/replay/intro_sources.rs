use super::{
    Sources, data_failure,
    index::{Case, InputProvider, Start},
    played::rows::{RowLocation, Rows},
    result::Outcome,
};
use crate::lock::Lock;
use game::production::played::intro_rooms::Start as Scene;
use oracle_record::FrameRecord;
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Segment {
    row: String,
    first: u64,
    last: u64,
}

impl Segment {
    fn len(&self) -> Option<u64> {
        self.last.checked_sub(self.first)?.checked_add(1)
    }

    pub(crate) fn qualify(&self, rows: &mut Rows<'_>, first: u64) -> Result<u64, Outcome> {
        let last = self
            .last
            .checked_sub(self.first)
            .and_then(|span| first.checked_add(span))
            .ok_or_else(|| data_failure(Some(first), "intro segment extent"))?;
        self.qualify_cut(rows, first, self.first)?;
        self.qualify_cut(rows, last, self.last)?;
        Ok(last)
    }

    fn qualify_cut(&self, rows: &mut Rows<'_>, cut: u64, local: u64) -> Result<(), Outcome> {
        let RowLocation {
            row,
            local_cut: frame,
        } = rows.place(cut)?;
        if row != self.row || frame != local {
            Err(data_failure(Some(cut), "intro segment movie coordinates"))
        } else {
            Ok(())
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(remote = "Scene", rename_all = "kebab-case")]
pub(crate) enum Room {
    Fight,
    Discovery,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Join {
    Room {
        #[serde(with = "Room")]
        scene: Scene,
        records: Segment,
    },
    Playback {
        segments: Vec<Segment>,
    },
    Discovery {
        segments: Vec<Segment>,
    },
    Flashback {
        handoff: RecordCut,
        segments: Vec<Segment>,
    },
}

struct Declared<'a> {
    provider: InputProvider,
    segments: &'a [Segment],
}

impl Join {
    fn declared(&self) -> Option<Declared<'_>> {
        match self {
            Self::Room { records, .. } if records.len() == Some(2) => Some(Declared {
                provider: InputProvider::IntroRoomJoinInputs,
                segments: std::slice::from_ref(records),
            }),
            Self::Playback { segments } => Some(Declared {
                provider: InputProvider::CinematicActorOpportunities,
                segments,
            }),
            Self::Discovery { segments } => Some(Declared {
                provider: InputProvider::DiscoveryInputs,
                segments,
            }),
            Self::Flashback { handoff, segments }
                if !handoff.row.is_empty() && handoff.cut != u64::MAX =>
            {
                Some(Declared {
                    provider: InputProvider::FlashbackInputs,
                    segments,
                })
            }
            Self::Room { .. } | Self::Flashback { .. } => None,
        }
    }

    pub(crate) fn is_valid(&self, case: &Case) -> bool {
        let (Some(first), Some(Declared { provider, segments })) =
            (case.first_cut(), self.declared())
        else {
            return false;
        };
        let Some(length) = case
            .end
            .cut_inclusive
            .checked_sub(first)
            .and_then(|span| span.checked_add(1))
        else {
            return false;
        };
        matches!(case.start, Start::CacheCut { .. })
            && case.inputs == provider
            && segments.iter().all(|s| !s.row.is_empty())
            && segments
                .iter()
                .try_fold(0u64, |count, s| count.checked_add(s.len()?))
                == Some(length)
    }
}

pub(crate) fn origin<'a>(
    case: &Case,
    sources: &'a Sources,
    lock: &'a Lock,
) -> Result<RecordedRun<'a>, Outcome> {
    let Start::CacheCut { frame } = case.start else {
        return Err(data_failure(None, "intro cache origin"));
    };
    source(&case.row, frame, sources, lock)
}

fn source<'a>(
    id: &str,
    frame: u64,
    sources: &'a Sources,
    lock: &'a Lock,
) -> Result<RecordedRun<'a>, Outcome> {
    let mut rows = super::played::open_rows(sources, lock, id)?;
    let RowLocation {
        row,
        local_cut: local,
    } = rows.place(frame)?;
    if row != id || local != frame {
        Err(data_failure(Some(frame), "intro seed row coordinate"))
    } else {
        let seed = rows.record(frame)?;
        Ok(RecordedRun { rows, seed })
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecordCut {
    row: String,
    cut: u64,
}

impl RecordCut {
    pub(crate) fn before<'a>(
        &self,
        first: SegmentStart<'_>,
        sources: &'a Sources,
        lock: &'a Lock,
    ) -> Result<RecordedRun<'a>, Outcome> {
        let mut records = source(&self.row, self.cut, sources, lock)?;
        let successor = self
            .cut
            .checked_add(1)
            .ok_or_else(|| data_failure(Some(first.cut), "intro handoff successor"))?;
        let RowLocation {
            row,
            local_cut: frame,
        } = records.rows.place(successor)?;
        if row != first.row || frame != first.cut {
            Err(data_failure(Some(first.cut), "intro handoff predecessor"))
        } else {
            Ok(records)
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SegmentStart<'a> {
    pub row: &'a str,
    pub cut: u64,
}

pub(crate) struct RecordedRun<'a> {
    pub rows: Rows<'a>,
    pub seed: FrameRecord,
}

pub(crate) fn visit(
    records: RecordedRun<'_>,
    segments: &[Segment],
    mut cuts: RangeInclusive<u64>,
    mut compare: impl FnMut(u64, &FrameRecord, &FrameRecord) -> Result<(), Outcome>,
) -> Result<(), Outcome> {
    let RecordedRun {
        mut rows,
        seed: mut previous,
    } = records;
    let mut before = previous.index;
    for segment in segments {
        let start = before
            .checked_add(1)
            .ok_or_else(|| data_failure(Some(before), "intro record successor"))?;
        let last = segment.qualify(&mut rows, start)?;
        for record in start..=last {
            let cut = cuts
                .next()
                .ok_or_else(|| data_failure(None, "intro segment past horizon"))?;
            let current = rows.record(record)?;
            require_consecutive(&previous, &current, cut)?;
            compare(cut, &previous, &current)?;
            previous = current;
        }
        before = last;
    }
    match cuts.next() {
        Some(cut) => Err(data_failure(Some(cut), "incomplete intro horizon")),
        None => Ok(()),
    }
}

fn require_consecutive(
    previous: &FrameRecord,
    current: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    if current.wram.len() != 0x2_0000
        || previous.video_frame.checked_add(1) != Some(current.video_frame)
    {
        Err(data_failure(Some(cut), "intro consecutive movie records"))
    } else {
        Ok(())
    }
}
