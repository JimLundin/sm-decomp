use crate::cache::Cache;
use crate::lock::{Frame, Lock, Row, RowId};
use crate::replay::cache_failure;
use crate::replay::readers::record_in_row;
use crate::replay::seeds;
use crate::replay::{data_failure, result::Outcome};
use oracle_record::FrameRecord;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use super::lag_schedule::{ModelWork, Schedule};

const PLAYED_JOIN: &str = "played rows join";

#[derive(Clone, Copy)]
struct ReachedRow {
    first: u64,
    index: usize,
}

impl ReachedRow {
    const fn end(self, row: &Row) -> u64 {
        self.first.saturating_add(row.frames.count())
    }

    fn locked(self, lock: &Lock) -> Option<&Row> {
        lock.rows.get(self.index)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct RowPosition {
    index: usize,
    local: u64,
}

struct Chain<'a> {
    lock: &'a Lock,
    root: &'a Path,
    seeds: seeds::Seeds<'a>,
    reached: Vec<ReachedRow>,
}

impl Chain<'_> {
    fn new<'a>(lock: &'a Lock, root: &'a Path, row: &str) -> Result<Chain<'a>, Outcome> {
        let id = RowId(row.to_owned());
        let index = lock
            .rows
            .iter()
            .position(|candidate| candidate.id == id)
            .ok_or_else(|| data_failure(None, "played lock row"))?;
        Ok(Chain {
            lock,
            root,
            seeds: seeds::Seeds::new(root),
            reached: Vec::from([ReachedRow { first: 0, index }]),
        })
    }

    fn locked(&self, reached: &ReachedRow) -> Option<&Row> {
        reached.locked(self.lock)
    }

    fn reach(&mut self, cut: u64) -> Result<ReachedRow, Outcome> {
        let current = self
            .reached
            .last()
            .copied()
            .ok_or_else(|| data_failure(Some(cut), "played rows"))?;
        let row = current
            .locked(self.lock)
            .ok_or_else(|| data_failure(Some(cut), "played rows"))?;
        let end = current.end(row);
        if cut >= end {
            let following = self
                .seeds
                .following(self.lock, row)
                .map_err(|_| data_failure(Some(cut), "played seed frames"))?
                .ok_or_else(|| data_failure(Some(cut), "played row continuing the last row"))?;
            self.reached.push(ReachedRow {
                first: end,
                index: following,
            });
            self.reach(cut)
        } else {
            Ok(current)
        }
    }

    fn place(&mut self, cut: u64) -> Result<RowPosition, Outcome> {
        let current = self.reach(cut)?;
        let own = cut
            .checked_sub(current.first)
            .ok_or_else(|| data_failure(Some(cut), "played rows"))?;
        Ok(RowPosition {
            index: self.reached.len().saturating_sub(1),
            local: own,
        })
    }
}

pub(crate) struct Rows<'a> {
    chain: Chain<'a>,
    cache: PathBuf,
    opened: Vec<Cache>,
    required_watch: Option<u32>,
    borrowed: Vec<&'static str>,
    masked: Vec<&'static str>,
    checkpoint_next: Option<u64>,
    lag_schedule: Option<&'a Schedule>,
    lag_work: Option<BTreeMap<u64, ModelWork>>,
    #[cfg(test)]
    pub(crate) clock_cuts: Vec<u64>,
    #[cfg(test)]
    pub(super) samples: BTreeMap<u64, Option<super::tests::Handoff>>,
}

#[derive(PartialEq)]
pub(crate) struct RoomFacts<'run> {
    production: &'run game::production::Production,
    return_timing: &'run super::return_timing::ReturnTiming,
    warning_picture: &'run super::warning::Picture,
}

pub(super) struct ReportSeed {
    pub(super) row: String,
    pub(super) start: u64,
    pub(super) seed_held: &'static [&'static str],
}

pub(crate) struct SeededCuts {
    pub(crate) seed: FrameRecord,
    pub(crate) cuts: std::ops::RangeInclusive<u64>,
}

struct Connected {
    current: FrameRecord,
    position: RowPosition,
}

pub(crate) struct JoinedCut {
    pub(crate) current: FrameRecord,
    pub(crate) place: RowLocation<String>,
}

pub(crate) struct Playback {
    pub(crate) previous: FrameRecord,
    pub(crate) controller: super::Controller,
    pub(crate) cuts: std::ops::RangeInclusive<u64>,
}

impl Playback {
    pub(crate) const fn new(
        previous: FrameRecord,
        controller: super::Controller,
        cuts: std::ops::RangeInclusive<u64>,
    ) -> Self {
        Self {
            previous,
            controller,
            cuts,
        }
    }
}

pub(crate) struct Replay {
    cuts: std::ops::RangeInclusive<u64>,
    controller: super::Controller,
    seed: FrameRecord,
    turn: Option<Turn>,
}

impl Replay {
    pub(crate) fn new(
        Playback {
            previous,
            controller,
            cuts,
        }: Playback,
    ) -> Self {
        Self {
            cuts,
            controller,
            seed: previous,
            turn: None,
        }
    }

    pub(crate) fn turn_at(&mut self, rows: &mut Rows, cut: u64) -> Result<&Turn, Outcome> {
        let latest = match &self.turn {
            Some(turn) => &turn.current,
            None => &self.seed,
        };
        let JoinedCut { current, place } = rows.joined_cut(cut, latest)?;
        let controller = self.controller;
        self.controller = controller.read(&current);
        let previous = match self.turn.take() {
            Some(turn) => turn.current,
            None => self.seed.clone(),
        };
        Ok(self.turn.insert(Turn {
            controller,
            previous,
            current,
            cut,
            place,
        }))
    }

    pub(crate) fn cuts(&self) -> std::ops::RangeInclusive<u64> {
        self.cuts.clone()
    }

    pub(crate) fn advance_before(
        &mut self,
        rows: &mut Rows,
        run: &mut super::Run,
        first: u64,
    ) -> Result<(), Outcome> {
        let &start = self.cuts.start();
        let &end = self.cuts.end();
        let split = first.max(start).min(end.saturating_add(1));
        self.cuts = split..=end;
        for cut in start..split {
            let _ = self.turn_at(rows, cut)?.advance(run)?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn advance(mut self, rows: &mut Rows, run: &mut super::Run) -> Result<(), Outcome> {
        for cut in self.cuts() {
            let _ = self.turn_at(rows, cut)?.advance(run)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RowLocation<Row> {
    pub(crate) row: Row,
    pub(crate) local_cut: u64,
}

impl<Row> RowLocation<Row> {
    pub(crate) const fn new(row: Row, local_cut: u64) -> Self {
        Self { row, local_cut }
    }
}

impl RowLocation<String> {
    pub(crate) const fn borrowed(&self) -> RowLocation<&str> {
        RowLocation::new(self.row.as_str(), self.local_cut)
    }
}

#[derive(Clone)]
pub(crate) struct Turn {
    pub(crate) controller: super::Controller,
    pub(crate) previous: FrameRecord,
    pub(crate) current: FrameRecord,
    pub(crate) cut: u64,
    pub(crate) place: RowLocation<String>,
}

impl Turn {
    pub(super) fn advance(&self, run: &mut super::Run) -> Result<super::TurnOutput, Outcome> {
        run.step_with_outputs(self)
    }

    #[cfg(test)]
    pub(crate) fn advance_checked(
        &self,
        run: &mut super::Run,
    ) -> Result<game::production::played::Outputs, Outcome> {
        let mut restored = run.restore_room(self.cut.saturating_sub(1))?;
        let direct = self.advance(run)?;
        self.check_continuation(&mut restored, run, &direct)?;
        Ok(direct.outputs)
    }

    pub(super) fn check_continuation(
        &self,
        restored: &mut super::Run,
        live: &super::Run,
        direct: &super::TurnOutput,
    ) -> Result<(), Outcome> {
        let replayed = self.advance(restored)?;
        if &replayed == direct && Self::is_same_room(restored, live) {
            Ok(())
        } else {
            Err(Outcome::CheckpointFailure { cut: self.cut })
        }
    }

    pub(crate) fn is_same_room(restored: &super::Run, live: &super::Run) -> bool {
        Self::room(restored) == Self::room(live)
    }

    pub(crate) const fn room<'run>(run: &'run super::Run<'_>) -> RoomFacts<'run> {
        RoomFacts {
            production: &run.production,
            return_timing: &run.return_timing,
            warning_picture: &run.warning_picture,
        }
    }

    pub(crate) fn fields(
        &self,
        run: &mut super::Run,
    ) -> Result<Vec<crate::replay::compare::Observation>, Outcome> {
        run.step(self)
    }
}

fn admit_watch(required: Option<u32>, cache: &Cache, cut: u64) -> Result<(), Outcome> {
    if matches!(required, Some(pc) if !cache.watched().contains(&pc)) {
        Err(data_failure(
            Some(cut),
            "missing required instruction watch",
        ))
    } else {
        Ok(())
    }
}

fn admit_once(seen: &mut Vec<&'static str>, items: &[&'static str]) {
    for item in items {
        if !seen.contains(item) {
            seen.push(item);
        }
    }
}

impl Rows<'_> {
    pub(super) fn admit(&mut self, borrowed: &[&'static str], masked: &[&'static str]) {
        admit_once(&mut self.borrowed, borrowed);
        admit_once(&mut self.masked, masked);
    }

    pub(super) fn report(
        &self,
        ReportSeed {
            row,
            start,
            seed_held,
        }: ReportSeed,
        held: u64,
        stop: super::Stop,
    ) -> super::Report {
        super::Report {
            row,
            start,
            held,
            stop,
            seed_held,
            borrowed: self.borrowed.clone(),
            masked: self.masked.clone(),
        }
    }

    pub(crate) fn open<'a>(
        lock: &'a Lock,
        root: &'a Path,
        cache: &Path,
        row: &str,
    ) -> Result<Rows<'a>, Outcome> {
        Ok(Rows {
            chain: Chain::new(lock, root, row)?,
            cache: cache.to_path_buf(),
            opened: Vec::new(),
            required_watch: None,
            borrowed: Vec::new(),
            masked: Vec::new(),
            checkpoint_next: None,
            lag_schedule: None,
            lag_work: None,
            #[cfg(test)]
            clock_cuts: Vec::new(),
            #[cfg(test)]
            samples: BTreeMap::new(),
        })
    }

    pub(crate) fn scheduled<'a>(
        lock: &'a Lock,
        root: &'a Path,
        cache: &Path,
        schedule: &'a Schedule,
    ) -> Result<Rows<'a>, Outcome> {
        Ok(Rows {
            lag_schedule: Some(schedule),
            ..Rows::open(lock, root, cache, super::lag_schedule::ROW)?
        })
    }

    #[cfg(test)]
    pub(super) const fn prove_checkpoints(&mut self) {
        self.checkpoint_next = Some(0);
    }

    pub(super) const fn is_proving_checkpoints(&self) -> bool {
        self.checkpoint_next.is_some()
    }

    pub(super) fn checkpoint_before(&self, cut: u64) -> Option<u64> {
        self.checkpoint_next.map(|_| cut.saturating_sub(1))
    }

    pub(super) const fn checked_checkpoint(&mut self, cut: u64) -> Result<(), Outcome> {
        let Some(next) = self.checkpoint_next else {
            return Ok(());
        };
        if next == cut {
            self.checkpoint_next = Some(cut.saturating_add(1));
            Ok(())
        } else {
            Err(Outcome::CheckpointFailure { cut })
        }
    }

    #[cfg(test)]
    pub(super) const fn checkpoints_checked(&self) -> Option<u64> {
        self.checkpoint_next
    }

    pub(super) fn collect_lag_work(&mut self) {
        self.lag_work = Some(BTreeMap::new());
    }

    pub(super) fn take_lag_work(&mut self, cut: u64) -> Option<ModelWork> {
        self.lag_work.as_mut()?.remove(&cut)
    }

    pub(super) fn lag_work(&mut self, frame: u64, record: &FrameRecord, work: ModelWork) {
        if let Some(lag) = self
            .lag_work
            .as_mut()
            .filter(|_| !super::is_finished(record))
        {
            let _ = lag.insert(frame, work);
        }
    }

    pub(super) fn extra_finished(&self) -> Result<Vec<u64>, Outcome> {
        let start = self
            .chain
            .reached
            .first()
            .ok_or_else(|| data_failure(None, "missing starting row"))?;
        Ok(match &self.lag_schedule {
            Some(schedule) => schedule.extra_completions().to_vec(),
            None => self
                .witnesses()?
                .front_end()?
                .extra_finished(
                    self.chain
                        .locked(start)
                        .ok_or_else(|| data_failure(None, "missing starting row"))?
                        .id
                        .as_str(),
                )
                .to_vec(),
        })
    }

    pub(crate) fn witnesses(&self) -> Result<super::witnesses::Witnesses, Outcome> {
        super::witnesses::read(self.chain.root)
    }

    pub(crate) const fn require_watch(&mut self, pc: u32) {
        self.required_watch = Some(pc);
    }

    pub(crate) fn place(&mut self, cut: u64) -> Result<RowLocation<String>, Outcome> {
        let position = self.chain.place(cut)?;
        Ok(RowLocation::new(
            self.row_name(cut, &position)?,
            position.local,
        ))
    }

    fn row_name(&self, cut: u64, position: &RowPosition) -> Result<String, Outcome> {
        let reached = self
            .chain
            .reached
            .get(position.index)
            .ok_or_else(|| data_failure(Some(cut), "played rows"))?;
        let row = self
            .chain
            .locked(reached)
            .ok_or_else(|| data_failure(Some(cut), "played rows"))?;
        Ok(row.id.as_str().to_owned())
    }

    pub(crate) fn joined(
        &mut self,
        cut: u64,
        previous: &FrameRecord,
    ) -> Result<FrameRecord, Outcome> {
        self.join(cut, previous, PLAYED_JOIN)
            .map(|joined| joined.current)
    }

    pub(crate) fn joined_cut(
        &mut self,
        cut: u64,
        previous: &FrameRecord,
    ) -> Result<JoinedCut, Outcome> {
        let Connected { current, position } = self.join(cut, previous, PLAYED_JOIN)?;
        let row = self.row_name(cut, &position)?;
        Ok(JoinedCut {
            current,
            place: RowLocation::new(row, position.local),
        })
    }

    pub(crate) fn successor(
        &mut self,
        cut: u64,
        previous: &FrameRecord,
    ) -> Result<FrameRecord, Outcome> {
        self.join(cut, previous, "disconnected native video frames")
            .map(|joined| joined.current)
    }

    fn join(
        &mut self,
        cut: u64,
        previous: &FrameRecord,
        refused: &str,
    ) -> Result<Connected, Outcome> {
        let position = self.chain.place(cut)?;
        let current = self.record_at(cut, &position)?;
        if current.video_frame == previous.video_frame.wrapping_add(1) {
            Ok(Connected { current, position })
        } else {
            Err(data_failure(Some(cut), refused))
        }
    }

    pub(crate) fn record(&mut self, cut: u64) -> Result<FrameRecord, Outcome> {
        let position = self.chain.place(cut)?;
        self.record_at(cut, &position)
    }

    fn record_at(&mut self, cut: u64, position: &RowPosition) -> Result<FrameRecord, Outcome> {
        let &RowPosition {
            index: place,
            local: own,
        } = position;
        self.admit_cache_through(place, cut)?;
        let cache = self
            .opened
            .get_mut(place)
            .ok_or_else(|| data_failure(Some(cut), "played rows"))?;
        admit_watch(self.required_watch, cache, cut)?;
        let first = cut.saturating_sub(own);
        let record = record_in_row(cache, first, Frame(own))?;
        let scheduled = self
            .lag_schedule
            .filter(|_| (1..=super::lag_schedule::LAST).contains(&cut));
        let record_cut = match scheduled {
            Some(schedule) => schedule.cut(cut, record.cut)?,
            None => record.cut,
        };
        Ok(FrameRecord {
            index: cut,
            cut: record_cut,
            ..record
        })
    }
    fn admit_cache_through(&mut self, place: usize, cut: u64) -> Result<(), Outcome> {
        for pending in self.opened.len()..=place {
            let reached = self
                .chain
                .reached
                .get(pending)
                .ok_or_else(|| data_failure(Some(cut), "played rows"))?;
            let row = self
                .chain
                .locked(reached)
                .ok_or_else(|| data_failure(Some(cut), "played rows"))?;
            let join = self.opened.last().map(|_| reached.first);
            self.opened
                .push(Cache::open(&self.cache, row).map_err(|error| cache_failure(join, &error))?);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
