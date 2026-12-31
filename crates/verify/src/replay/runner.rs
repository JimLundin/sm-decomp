use std::collections::BTreeMap;

use super::compare::Observation;
use super::index::{Borrowed, Case, Checkpoints};
use super::readers::{
    ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader, Projection,
};
use super::result::{Counts, Outcome, at};
use super::{append_digest, compared, data_failure};
use game::production::{Production, SavedProduction};

fn save_cut(production: &Production, cut: u64) -> Result<SavedProduction, Outcome> {
    production
        .save()
        .map_err(|_| Outcome::CheckpointFailure { cut })
}

fn counted(total: usize, amount: usize) -> Result<usize, Outcome> {
    total
        .checked_add(amount)
        .ok_or_else(|| data_failure(None, "receipt count range"))
}

#[cfg(test)]
impl AdmittedCase {
    pub(crate) fn execute(&mut self, cut: u64) -> Result<ExpectedCut, Outcome> {
        let observed = observe_cut(
            &mut self.inputs,
            &mut self.production,
            &mut self.actual,
            cut,
        )?;
        compare_expected(&mut self.expected, &self.inputs, &observed, cut)
    }
}

fn observe_cut(
    inputs: &mut InputReader,
    production: &mut Production,
    actual: &mut ActualReader,
    cut: u64,
) -> Result<Vec<Observation>, Outcome> {
    let output = inputs
        .advance(production, cut)
        .map_err(|outcome| at(cut, outcome))?;
    actual
        .accept(
            inputs,
            production,
            Projection {
                outputs: output,
                cut,
            },
        )
        .map_err(|outcome| at(cut, outcome))
}

fn compare_expected(
    expected: &mut ExpectedReader,
    inputs: &InputReader,
    observed: &[Observation],
    cut: u64,
) -> Result<ExpectedCut, Outcome> {
    let comparison = expected
        .read(inputs, cut)
        .map_err(|outcome| at(cut, outcome))?;
    compared(cut, &comparison.fields, observed)?;
    Ok(comparison)
}

#[derive(Default)]
pub(crate) struct Receipt {
    pub(crate) counts: Counts,
    digest: Vec<u8>,
}

pub(crate) struct Continuations<S>(Vec<S>);

impl<S> Continuations<S> {
    pub(crate) const fn new() -> Self {
        Self(Vec::new())
    }

    pub(crate) fn held(&mut self, restored: S) -> core::slice::IterMut<'_, S> {
        self.0.push(restored);
        self.0.iter_mut()
    }

    pub(crate) fn finish(self, result: &mut Receipt) -> Result<(), Outcome> {
        result.restored(self.0.len())
    }
}

impl Receipt {
    pub(crate) fn restored(&mut self, amount: usize) -> Result<(), Outcome> {
        self.counts = Counts {
            restorations: counted(self.counts.restorations, amount)?,
            ..self.counts.clone()
        };
        Ok(())
    }

    pub(crate) fn pending(&mut self) -> Result<(), Outcome> {
        self.counts = Counts {
            pending_boundaries: counted(self.counts.pending_boundaries, 1)?,
            ..self.counts.clone()
        };
        Ok(())
    }

    fn pending_capture(&mut self, production: &Production) -> Result<(), Outcome> {
        match pending_write(production) {
            SaveWrite::Pending => self.pending(),
            SaveWrite::Settled => Ok(()),
        }
    }

    pub(crate) fn resumed(&mut self) -> Result<(), Outcome> {
        self.counts = Counts {
            pending_restorations: counted(self.counts.pending_restorations, 1)?,
            ..self.counts.clone()
        };
        Ok(())
    }

    pub(crate) fn published(&mut self) -> Result<(), Outcome> {
        self.counts = Counts {
            publications: counted(self.counts.publications, 1)?,
            ..self.counts.clone()
        };
        Ok(())
    }

    pub(crate) fn digest(&self) -> String {
        if self.digest.is_empty() {
            String::new()
        } else {
            crate::lock::Sha256::of(&self.digest).to_string()
        }
    }

    pub(crate) fn record(
        &mut self,
        expected: &ExpectedCut,
        null: &[Observation],
        cut: u64,
    ) -> Result<(), Outcome> {
        let null_fields = expected
            .semantics
            .iter()
            .filter(|field| null.contains(field))
            .count();
        self.counts = Counts {
            cuts: counted(self.counts.cuts, 1)?,
            fields: counted(self.counts.fields, expected.semantic_count)?,
            outputs: counted(self.counts.outputs, expected.output_count)?,
            replies: counted(self.counts.replies, expected.replies)?,
            null_fields: counted(self.counts.null_fields, null_fields)?,
            null_cuts: counted(
                self.counts.null_cuts,
                super::compare::compare(&expected.fields, null)
                    .iter()
                    .count(),
            )?,
            ..self.counts.clone()
        };
        append_digest(&mut self.digest, cut, &expected.fields)
    }
}

pub(crate) fn run(
    case: &Case<Borrowed>,
    admitted: AdmittedCase,
    result: &mut Receipt,
) -> Result<(), Outcome> {
    if admitted.schedule.last() == Some(&case.end.cut_inclusive) {
        let origin = origin_checkpoint(
            case,
            &admitted.inputs,
            &admitted.production,
            &admitted.actual,
        )?;
        run_schedule(admitted, case.checkpoints, origin, result)
    } else {
        Err(data_failure(None, "complete declared comparison schedule"))
    }
}

struct ScheduledReplay {
    schedule: Vec<u64>,
    expected: ExpectedReader,
    inputs: InputReader,
    actual: ActualReader,
    production: Production,
}

impl ScheduledReplay {
    fn from_admission(case: AdmittedCase) -> Self {
        Self {
            schedule: case.schedule,
            expected: case.expected,
            inputs: case.inputs,
            actual: case.actual,
            production: case.production,
        }
    }
}

pub(super) fn run_schedule(
    admitted: AdmittedCase,
    policy: Checkpoints,
    origin: Option<CutCheckpoint>,
    result: &mut Receipt,
) -> Result<(), Outcome> {
    let replay = ScheduledReplay::from_admission(admitted);
    let mut checkpoints = CheckpointCapture {
        origin,
        saved: Vec::new(),
        limit: replay.schedule.len(),
    };
    if matches!(replay.actual, ActualReader::StandingBody) {
        checkpoints.saved.extend(checkpoints.origin.take());
    }
    let mut run = ScheduleRun {
        replay,
        checkpoints,
        policy,
    };
    let stop = run
        .replay
        .schedule
        .clone()
        .into_iter()
        .find_map(|cut| run.cut(result, cut).transpose())
        .transpose()?;
    verify_checkpoints(
        &mut run.replay,
        &run.checkpoints.saved,
        stop.as_ref(),
        result,
    )?;
    match stop {
        Some(boundary) => Err(boundary.outcome),
        None => Ok(()),
    }
}

struct ScheduleRun {
    replay: ScheduledReplay,
    checkpoints: CheckpointCapture,
    policy: Checkpoints,
}

impl ScheduleRun {
    fn cut(
        &mut self,
        result: &mut Receipt,
        cut: u64,
    ) -> Result<Option<UnsupportedBoundary>, Outcome> {
        let replay = &mut self.replay;
        let null = replay
            .actual
            .held(&replay.inputs, &replay.production)
            .map_err(|outcome| at(cut, outcome))?;
        match observe_cut(
            &mut replay.inputs,
            &mut replay.production,
            &mut replay.actual,
            cut,
        )
        .and_then(|observed| compare_expected(&mut replay.expected, &replay.inputs, &observed, cut))
        {
            Ok(expected) => result
                .record(&expected, &null, cut)
                .and_then(|()| self.capture(result, cut))
                .map(|()| None),
            Err(outcome) => self.unsupported_boundary(cut, outcome),
        }
    }

    const fn unsupported_boundary(
        &self,
        cut: u64,
        outcome: Outcome,
    ) -> Result<Option<UnsupportedBoundary>, Outcome> {
        if matches!(outcome, Outcome::Unsupported { .. }) && !self.checkpoints.saved.is_empty() {
            Ok(Some(UnsupportedBoundary { cut, outcome }))
        } else {
            Err(outcome)
        }
    }

    fn capture(&mut self, result: &mut Receipt, cut: u64) -> Result<(), Outcome> {
        if self.policy == Checkpoints::Required {
            result.pending_capture(&self.replay.production)?;
            self.checkpoints
                .record(&self.replay.production, &self.replay.actual, cut)?;
        }
        Ok(())
    }
}

struct UnsupportedBoundary {
    cut: u64,
    outcome: Outcome,
}

struct CheckpointCapture {
    origin: Option<CutCheckpoint>,
    saved: Vec<CutCheckpoint>,
    limit: usize,
}

impl CheckpointCapture {
    fn record(
        &mut self,
        production: &Production,
        actual: &ActualReader,
        cut: u64,
    ) -> Result<(), Outcome> {
        if self.saved.len() < self.limit {
            let checkpoint = match self.origin.take() {
                Some(origin) => origin,
                None => capture_checkpoint(production, actual, cut)?,
            };
            self.saved.push(checkpoint);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveWrite {
    Settled,
    Pending,
}

fn verify_checkpoints(
    proof: &mut ScheduledReplay,
    checkpoints: &[CutCheckpoint],
    stop: Option<&UnsupportedBoundary>,
    result: &mut Receipt,
) -> Result<(), Outcome> {
    let mut joined = JoinedWrites::default();
    for (index, saved) in checkpoints.iter().enumerate() {
        let write = match joined.take(index) {
            Some(write) => write,
            None => continue_checkpoint(
                proof,
                &mut joined,
                CheckpointSuffix {
                    index,
                    checkpoints,
                    stop,
                },
                saved,
            )?,
        };
        credit_restoration(result, write)?;
    }
    Ok(())
}

#[derive(Default)]
struct JoinedWrites {
    by_checkpoint: BTreeMap<usize, SaveWrite>,
}

impl JoinedWrites {
    fn take(&mut self, index: usize) -> Option<SaveWrite> {
        self.by_checkpoint.remove(&index)
    }

    fn join(&mut self, ordinal: usize, write: SaveWrite) {
        let _ = self.by_checkpoint.insert(ordinal, write);
    }
}

#[derive(Clone, Copy)]
struct CheckpointSuffix<'a> {
    index: usize,
    checkpoints: &'a [CutCheckpoint],
    stop: Option<&'a UnsupportedBoundary>,
}

struct Restored {
    production: Production,
    actual: ActualReader,
}

impl Restored {
    fn join(&mut self, joined: &mut JoinedWrites, ordinal: usize, checkpoint: &CutCheckpoint) {
        if let Some(saved_write) = joined_checkpoint(self, checkpoint) {
            joined.join(ordinal, saved_write);
        }
    }

    fn adopt(&mut self, production: Production, actual: ActualReader) {
        self.production = production;
        self.actual = actual;
    }
}

fn continue_checkpoint(
    proof: &mut ScheduledReplay,
    joined: &mut JoinedWrites,
    suffix: CheckpointSuffix<'_>,
    checkpoint: &CutCheckpoint,
) -> Result<SaveWrite, Outcome> {
    let start = checkpoint.cut;
    let failed = Outcome::CheckpointFailure { cut: start };
    let mut restored = restore_checkpoint(proof, checkpoint, &failed)?;
    let write = pending_write(&restored.production);
    let compared_suffix = proof
        .schedule
        .iter()
        .copied()
        .filter(|&cut| cut > start)
        .take_while(|&cut| !matches!(suffix.stop, Some(boundary) if cut == boundary.cut));
    let mut later = suffix
        .checkpoints
        .iter()
        .enumerate()
        .skip(suffix.index.saturating_add(1))
        .peekable();
    let boundary_failure = suffix.stop.map(|_| &failed);
    for cut in compared_suffix {
        compared_restoration(&mut proof.inputs, &mut proof.expected, &mut restored, cut).map_err(
            |failure| match boundary_failure {
                Some(boundary) => boundary.clone(),
                None => failure,
            },
        )?;
        if let Some((ordinal, next)) = later.next_if(|(_, next)| next.cut == cut) {
            restored.join(joined, ordinal, next);
        }
    }
    check_boundary(proof, &mut restored, suffix.stop, &failed)?;
    settled(proof, &restored, write, failed)
}

fn restore_checkpoint(
    proof: &ScheduledReplay,
    checkpoint: &CutCheckpoint,
    failed: &Outcome,
) -> Result<Restored, Outcome> {
    let CutCheckpoint {
        saved,
        actual: projection,
        ..
    } = checkpoint;
    Ok(Restored {
        production: proof
            .production
            .restore_from(saved)
            .map_err(|_| failed.clone())?,
        actual: projection.clone(),
    })
}

fn settled(
    proof: &ScheduledReplay,
    restored: &Restored,
    write: SaveWrite,
    failed: Outcome,
) -> Result<SaveWrite, Outcome> {
    if restored.production.state() != proof.production.state()
        || !has_touchdown_agreement(&proof.inputs, &restored.actual, &proof.actual)
    {
        Err(failed)
    } else {
        Ok(write)
    }
}

fn compared_restoration(
    inputs: &mut InputReader,
    expected: &mut ExpectedReader,
    restored: &mut Restored,
    cut: u64,
) -> Result<(), Outcome> {
    let _ = observe_cut(inputs, &mut restored.production, &mut restored.actual, cut)
        .and_then(|observed| compare_expected(expected, inputs, &observed, cut))?;
    Ok(())
}

fn joined_checkpoint(restored: &mut Restored, checkpoint: &CutCheckpoint) -> Option<SaveWrite> {
    let CutCheckpoint {
        saved: next_save,
        actual: next_actual,
        ..
    } = checkpoint;
    if &restored.actual == next_actual {
        adopt_checkpoint(restored, next_save, next_actual)
    } else {
        None
    }
}

fn adopt_checkpoint(
    restored: &mut Restored,
    next_save: &SavedProduction,
    next_actual: &ActualReader,
) -> Option<SaveWrite> {
    let next = restored
        .production
        .restore_from(next_save)
        .ok()
        .filter(|next| next == &restored.production)?;
    let write = pending_write(&next);
    restored.adopt(next, next_actual.clone());
    Some(write)
}

fn check_boundary(
    proof: &mut ScheduledReplay,
    restored: &mut Restored,
    stop: Option<&UnsupportedBoundary>,
    failed: &Outcome,
) -> Result<(), Outcome> {
    let Some(boundary) = stop else {
        return Ok(());
    };
    let resumed = observe_cut(
        &mut proof.inputs,
        &mut restored.production,
        &mut restored.actual,
        boundary.cut,
    )
    .and_then(|observed| {
        compare_expected(&mut proof.expected, &proof.inputs, &observed, boundary.cut)
    });
    if resumed.as_ref().err() != Some(&boundary.outcome)
        || restored.production != proof.production
        || !restored.actual.has_matching_retention(&proof.actual)
    {
        Err(failed.clone())
    } else {
        Ok(())
    }
}

fn credit_restoration(result: &mut Receipt, write: SaveWrite) -> Result<(), Outcome> {
    if write == SaveWrite::Pending {
        result.resumed()?;
    }
    result.restored(1)
}

fn pending_write(production: &Production) -> SaveWrite {
    if production.scoped_blackout().is_some()
        && matches!(production.world().cartridge.as_deref(), Some(cartridge)
            if matches!(cartridge.state.pending, ::save_files::PendingAction::Write { .. }))
    {
        SaveWrite::Pending
    } else {
        SaveWrite::Settled
    }
}

#[derive(Clone)]
pub(super) struct CutCheckpoint {
    cut: u64,
    saved: SavedProduction,
    actual: ActualReader,
}

fn capture_checkpoint(
    production: &Production,
    actual: &ActualReader,
    cut: u64,
) -> Result<CutCheckpoint, Outcome> {
    Ok(CutCheckpoint {
        cut,
        saved: save_cut(production, cut)?,
        actual: actual.clone(),
    })
}

fn origin_checkpoint(
    case: &Case<Borrowed>,
    inputs: &InputReader,
    production: &Production,
    actual: &ActualReader,
) -> Result<Option<CutCheckpoint>, Outcome> {
    use super::index::{InputProvider, Start};
    match (&case.checkpoints, &case.start) {
        (Checkpoints::Required, &Start::CacheCut { frame }) => {
            if matches!(actual, ActualReader::StandingBody)
                || matches!(inputs, InputReader::MovementTouchdown(_))
                || case.inputs == InputProvider::OrdinaryPowerLaunch
                || case.inputs == InputProvider::ObservedProgressEvents
                || (case.inputs == InputProvider::PrecedingCutMovement
                    && case
                        .checked_expectations(&super::movement::NAMES)?
                        .has_field(super::movement::LANDING_FLOOR)
                    && frame.checked_add(1) == Some(case.end.cut_inclusive))
            {
                capture_checkpoint(production, actual, frame).map(Some)
            } else {
                Ok(None)
            }
        }
        _ => Ok(None),
    }
}

fn has_touchdown_agreement(
    inputs: &InputReader,
    restored: &ActualReader,
    direct: &ActualReader,
) -> bool {
    !matches!(inputs, InputReader::MovementTouchdown(_)) || restored.has_matching_retention(direct)
}

#[cfg(test)]
mod tests;
