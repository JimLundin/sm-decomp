use super::{
    Sources, data_failure,
    index::{Borrowed, Case, InputProvider, Start},
    played::rows::{RowLocation, Rows},
    result::Outcome,
};
use crate::lock::Lock;
use game::production::played::intro_rooms;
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

    pub(crate) fn qualify(&self, rows: &mut Rows, first: u64) -> Result<u64, Outcome> {
        let last = self
            .last
            .checked_sub(self.first)
            .and_then(|span| first.checked_add(span))
            .ok_or_else(|| data_failure(Some(first), "intro segment extent"))?;
        self.qualify_cut(rows, first, self.first)?;
        self.qualify_cut(rows, last, self.last)?;
        Ok(last)
    }

    fn qualify_cut(&self, rows: &mut Rows, cut: u64, local: u64) -> Result<(), Outcome> {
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

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Join {
    Room {
        scene: intro_rooms::RoomStart,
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

fn room_provider(records: &Segment) -> Option<InputProvider> {
    if records.len() == Some(2) {
        Some(InputProvider::IntroRoomJoin)
    } else {
        None
    }
}

const fn flashback_provider(handoff: &RecordCut) -> Option<InputProvider> {
    if !handoff.row.is_empty() && handoff.cut != u64::MAX {
        Some(InputProvider::FlashbackSegments)
    } else {
        None
    }
}

impl Join {
    fn provider(&self) -> Option<InputProvider> {
        match self {
            Self::Room { records, .. } => room_provider(records),
            Self::Playback { .. } => Some(InputProvider::CinematicActorSegments),
            Self::Discovery { .. } => Some(InputProvider::DiscoverySegments),
            Self::Flashback { handoff, .. } => flashback_provider(handoff),
        }
    }

    fn segments(&self) -> &[Segment] {
        match self {
            Self::Room { records, .. } => std::slice::from_ref(records),
            Self::Playback { segments }
            | Self::Discovery { segments }
            | Self::Flashback { segments, .. } => segments,
        }
    }

    pub(crate) fn is_valid(&self, case: &Case<Borrowed>) -> bool {
        let length = case
            .first_cut()
            .and_then(|first| case.end.cut_inclusive.checked_sub(first))
            .and_then(|span| span.checked_add(1));
        length.is_some()
            && matches!(case.start, Start::CacheCut { .. })
            && self.provider() == Some(case.inputs)
            && self.segments().iter().all(|s| !s.row.is_empty())
            && self.record_count() == length
    }

    fn record_count(&self) -> Option<u64> {
        self.segments()
            .iter()
            .try_fold(0u64, |count, s| count.checked_add(s.len()?))
    }
}

pub(crate) fn origin<'a>(
    case: &Case<Borrowed>,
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
        first: &SegmentStart,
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

pub(crate) struct SegmentStart {
    pub row: String,
    pub cut: u64,
}

pub(crate) struct RecordedRun<'a> {
    pub rows: Rows<'a>,
    pub seed: FrameRecord,
}

pub(crate) fn visit<T>(
    records: RecordedRun,
    segments: &[Segment],
    cuts: RangeInclusive<u64>,
    mut read: impl FnMut(u64, &FrameRecord, &FrameRecord) -> Result<T, Outcome>,
) -> Result<Vec<T>, Outcome> {
    let RecordedRun { mut rows, seed } = records;
    let before = seed.index;
    let mut visit = Visit {
        previous: seed,
        before,
        cuts,
        read: Vec::new(),
    };
    for segment in segments {
        visit.segment(&mut rows, segment, &mut read)?;
    }
    visit.finish()
}

struct Visit<T> {
    previous: FrameRecord,
    before: u64,
    cuts: RangeInclusive<u64>,
    read: Vec<T>,
}

impl<T> Visit<T> {
    fn segment(
        &mut self,
        rows: &mut Rows,
        segment: &Segment,
        read: &mut impl FnMut(u64, &FrameRecord, &FrameRecord) -> Result<T, Outcome>,
    ) -> Result<(), Outcome> {
        let before = self.before;
        let start = before
            .checked_add(1)
            .ok_or_else(|| data_failure(Some(before), "intro record successor"))?;
        let last = segment.qualify(rows, start)?;
        for record in start..=last {
            let cut = self
                .cuts
                .next()
                .ok_or_else(|| data_failure(None, "intro segment past horizon"))?;
            let current = rows.record(record)?;
            require_consecutive(&self.previous, &current, cut)?;
            self.read.push(read(cut, &self.previous, &current)?);
            self.previous = current;
        }
        self.before = last;
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<T>, Outcome> {
        match self.cuts.next() {
            Some(cut) => Err(data_failure(Some(cut), "incomplete intro horizon")),
            None => Ok(self.read),
        }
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
