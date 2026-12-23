use std::collections::BTreeMap;

use super::compare::Observation;
use super::index::{Case, Checkpoints};
use super::readers::{
    ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader, Projection,
};
use super::result::{Outcome, at};
use super::{append_digest, compared, data_failure};
use game::production::{Production, SavedProduction};

fn save_cut(production: &Production, cut: u64) -> Result<SavedProduction, Outcome> {
    production
        .save()
        .map_err(|_| Outcome::CheckpointFailure { cut })
}

fn count(counter: &mut usize, amount: usize) -> Result<(), Outcome> {
    *counter = counter
        .checked_add(amount)
        .ok_or_else(|| data_failure(None, "receipt count range"))?;
    Ok(())
}

pub(crate) struct CutReader<'a> {
    pub(crate) inputs: &'a mut InputReader,
    pub(crate) expected: &'a mut ExpectedReader,
}

impl CutReader<'_> {
    pub(crate) fn execute(
        &mut self,
        production: &mut Production,
        actual: &mut ActualReader,
        cut: u64,
    ) -> Result<ExpectedCut, Outcome> {
        let output = self
            .inputs
            .advance(production, cut)
            .map_err(|outcome| at(cut, outcome))?;
        let observed = actual
            .accept(
                self.inputs,
                Projection {
                    production,
                    outputs: output,
                    cut,
                },
            )
            .map_err(|outcome| at(cut, outcome))?;
        let expected = self
            .expected
            .read(cut)
            .map_err(|outcome| at(cut, outcome))?;
        compared(cut, &expected.fields, &observed)?;
        Ok(expected)
    }
}

#[derive(Default)]
pub(crate) struct Receipt {
    pub(crate) counts: super::result::Counts,
    digest: Vec<u8>,
}

struct Continuation<S> {
    saved_cut: u64,
    restored: S,
}

pub(crate) struct Continuations<S>(Vec<Continuation<S>>);

impl<S> Continuations<S> {
    pub(crate) const fn new() -> Self {
        Self(Vec::new())
    }

    pub(crate) fn check(
        &mut self,
        origin: u64,
        restored: S,
        mut compare: impl FnMut(u64, &mut S) -> Result<(), Outcome>,
    ) -> Result<(), Outcome> {
        self.0.push(Continuation {
            saved_cut: origin,
            restored,
        });
        for continuation in &mut self.0 {
            compare(continuation.saved_cut, &mut continuation.restored)?;
        }
        Ok(())
    }

    pub(crate) fn finish(self, result: &mut Receipt) -> Result<(), Outcome> {
        result.restored(self.0.len())
    }
}

impl Receipt {
    pub(crate) fn restored(&mut self, amount: usize) -> Result<(), Outcome> {
        count(&mut self.counts.restorations, amount)
    }

    pub(crate) fn pending(&mut self) -> Result<(), Outcome> {
        count(&mut self.counts.pending_boundaries, 1)
    }

    pub(crate) fn resumed(&mut self) -> Result<(), Outcome> {
        count(&mut self.counts.pending_restorations, 1)
    }

    pub(crate) fn published(&mut self) -> Result<(), Outcome> {
        count(&mut self.counts.publications, 1)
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
        count(&mut self.counts.cuts, 1)?;
        count(&mut self.counts.fields, expected.semantic_count)?;
        count(&mut self.counts.outputs, expected.output_count)?;
        count(&mut self.counts.replies, expected.replies)?;
        count(
            &mut self.counts.null_fields,
            expected
                .semantics
                .iter()
                .filter(|field| null.contains(field))
                .count(),
        )?;
        if super::compare::compare(&expected.fields, null).is_ok() {
            count(&mut self.counts.null_cuts, 1)?;
        }
        append_digest(&mut self.digest, cut, &expected.fields)
    }
}

pub(crate) fn run(
    case: &Case,
    admitted: AdmittedCase,
    result: &mut Receipt,
) -> Result<(), Outcome> {
    if admitted.schedule.last() != Some(&case.end.cut_inclusive) {
        return Err(data_failure(None, "complete declared comparison schedule"));
    }
    let origin = origin_checkpoint(
        case,
        &admitted.inputs,
        &admitted.production,
        &admitted.actual,
    )?;
    run_schedule(admitted, case.checkpoints, origin, result)
}

pub(super) fn run_schedule(
    admitted: AdmittedCase,
    policy: Checkpoints,
    origin: Option<CutCheckpoint>,
    result: &mut Receipt,
) -> Result<(), Outcome> {
    let AdmittedCase {
        mut production,
        mut actual,
        mut inputs,
        expected: mut expectation,
        schedule,
    } = admitted;
    let mut reader = CutReader {
        inputs: &mut inputs,
        expected: &mut expectation,
    };
    let mut checkpoints = CheckpointCapture {
        origin,
        saved: Vec::new(),
        limit: schedule.len(),
    };
    if matches!(actual, ActualReader::StandingBody) {
        checkpoints.saved.extend(checkpoints.origin.take());
    }
    let mut stop = None;
    for cut in &schedule {
        let null = actual
            .held(&production)
            .map_err(|outcome| at(*cut, outcome))?;
        let expected = match reader.execute(&mut production, &mut actual, *cut) {
            Ok(compared) => compared,
            Err(outcome @ Outcome::Unsupported { .. }) if !checkpoints.saved.is_empty() => {
                stop = Some(UnsupportedBoundary { cut: *cut, outcome });
                break;
            }
            Err(outcome) => return Err(outcome),
        };
        result.record(&expected, &null, *cut)?;
        if policy == Checkpoints::Required {
            checkpoints.record(
                CheckpointPosition {
                    production: &production,
                    actual: &actual,
                    cut: *cut,
                },
                result,
            )?;
        }
    }
    verify_checkpoints(
        &mut CheckpointProof {
            reader: &mut reader,
            production: &production,
            actual: &actual,
            schedule: &schedule,
        },
        &checkpoints.saved,
        stop.as_ref(),
        result,
    )?;
    if let Some(boundary) = stop {
        return Err(boundary.outcome);
    }
    Ok(())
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

#[derive(Clone, Copy)]
struct CheckpointPosition<'a> {
    production: &'a Production,
    actual: &'a ActualReader,
    cut: u64,
}

impl CheckpointCapture {
    fn record(
        &mut self,
        position: CheckpointPosition<'_>,
        result: &mut Receipt,
    ) -> Result<(), Outcome> {
        if pending_write(position.production) == SaveWrite::Pending {
            result.pending()?;
        }
        if self.saved.len() >= self.limit {
            return Ok(());
        }
        let checkpoint = if let Some(origin) = self.origin.take() {
            origin
        } else {
            capture_checkpoint(position.production, position.actual, position.cut)?
        };
        self.saved.push(checkpoint);
        Ok(())
    }
}

struct CheckpointProof<'a, 'r> {
    reader: &'a mut CutReader<'r>,
    production: &'a Production,
    actual: &'a ActualReader,
    schedule: &'a [u64],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveWrite {
    Settled,
    Pending,
}

type JoinedCheckpoints = BTreeMap<usize, SaveWrite>;

fn verify_checkpoints(
    proof: &mut CheckpointProof<'_, '_>,
    checkpoints: &[CutCheckpoint],
    stop: Option<&UnsupportedBoundary>,
    result: &mut Receipt,
) -> Result<(), Outcome> {
    let mut joined = JoinedCheckpoints::new();
    for (index, saved) in checkpoints.iter().enumerate() {
        let suffix = CheckpointSuffix {
            index,
            checkpoints,
            stop,
        };
        let write = checkpoint_write(proof, &mut joined, suffix, saved)?;
        credit_restoration(result, write)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct CheckpointSuffix<'a> {
    index: usize,
    checkpoints: &'a [CutCheckpoint],
    stop: Option<&'a UnsupportedBoundary>,
}

fn checkpoint_write(
    proof: &mut CheckpointProof<'_, '_>,
    joined: &mut JoinedCheckpoints,
    suffix: CheckpointSuffix<'_>,
    saved: &CutCheckpoint,
) -> Result<SaveWrite, Outcome> {
    if let Some(write) = joined.remove(&suffix.index) {
        return Ok(write);
    }
    continue_checkpoint(proof, joined, suffix, saved)
}

struct Restored {
    production: Production,
    actual: ActualReader,
}

fn continue_checkpoint(
    proof: &mut CheckpointProof<'_, '_>,
    joined: &mut JoinedCheckpoints,
    suffix: CheckpointSuffix<'_>,
    checkpoint: &CutCheckpoint,
) -> Result<SaveWrite, Outcome> {
    let CutCheckpoint {
        cut: start,
        saved,
        actual: projection,
    } = checkpoint;
    let failed = Outcome::CheckpointFailure { cut: *start };
    let mut restored = Restored {
        production: proof
            .production
            .restore_from(saved)
            .map_err(|_| failed.clone())?,
        actual: projection.clone(),
    };
    let write = pending_write(&restored.production);
    let compared_suffix = proof
        .schedule
        .iter()
        .filter(|cut| *cut > start)
        .take_while(|cut| !matches!(suffix.stop, Some(boundary) if *cut == &boundary.cut));
    let mut later = suffix
        .checkpoints
        .iter()
        .enumerate()
        .skip(suffix.index.saturating_add(1))
        .peekable();
    let boundary_failure = suffix.stop.map(|_| &failed);
    for cut in compared_suffix {
        compared_restoration(proof, &mut restored, *cut, boundary_failure)?;
        if let Some((ordinal, next)) = later.next_if(|(_, next)| &next.cut == cut)
            && let Some(saved_write) = joined_checkpoint(&mut restored, next)
        {
            let _ = joined.insert(ordinal, saved_write);
        }
    }
    check_boundary(proof, &mut restored, suffix.stop, &failed)?;
    if restored.production.state() != proof.production.state()
        || !touchdown_outputs_hold(proof.reader.inputs, &restored.actual, proof.actual)
    {
        Err(failed)
    } else {
        Ok(write)
    }
}

fn compared_restoration(
    proof: &mut CheckpointProof<'_, '_>,
    restored: &mut Restored,
    cut: u64,
    boundary_failure: Option<&Outcome>,
) -> Result<(), Outcome> {
    let resumed = proof
        .reader
        .execute(&mut restored.production, &mut restored.actual, cut);
    match boundary_failure {
        Some(failed) => {
            let _ = resumed.map_err(|_| failed.clone())?;
        }
        None => {
            let _ = resumed?;
        }
    }
    Ok(())
}

fn joined_checkpoint(restored: &mut Restored, checkpoint: &CutCheckpoint) -> Option<SaveWrite> {
    let CutCheckpoint {
        saved: next_save,
        actual: next_actual,
        ..
    } = checkpoint;
    if &restored.actual != next_actual {
        return None;
    }
    let next = restored.production.restore_from(next_save).ok()?;
    if next != restored.production {
        return None;
    }
    let write = pending_write(&next);
    restored.production = next;
    restored.actual = next_actual.clone();
    Some(write)
}

fn check_boundary(
    proof: &mut CheckpointProof<'_, '_>,
    restored: &mut Restored,
    stop: Option<&UnsupportedBoundary>,
    failed: &Outcome,
) -> Result<(), Outcome> {
    let Some(boundary) = stop else {
        return Ok(());
    };
    let resumed =
        proof
            .reader
            .execute(&mut restored.production, &mut restored.actual, boundary.cut);
    if resumed.as_ref().err() != Some(&boundary.outcome)
        || &restored.production != proof.production
        || !restored.actual.same_retained_outputs(proof.actual)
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
    case: &Case,
    inputs: &InputReader,
    production: &Production,
    actual: &ActualReader,
) -> Result<Option<CutCheckpoint>, Outcome> {
    use super::index::{InputProvider, Start};
    if case.checkpoints == Checkpoints::Omitted {
        return Ok(None);
    }
    let Start::CacheCut { frame } = &case.start else {
        return Ok(None);
    };
    if matches!(actual, ActualReader::StandingBody)
        || matches!(inputs, InputReader::MovementTouchdown(_))
        || case.inputs == InputProvider::ObservedFixedProgressEvents
        || (case.inputs == InputProvider::PrecedingCutMovementInputs
            && case
                .checked_expectations(&super::movement::NAMES)?
                .declares(super::movement::LANDING_FLOOR)
            && frame.checked_add(1) == Some(case.end.cut_inclusive))
    {
        capture_checkpoint(production, actual, *frame).map(Some)
    } else {
        Ok(None)
    }
}

fn touchdown_outputs_hold(
    inputs: &InputReader,
    restored: &ActualReader,
    direct: &ActualReader,
) -> bool {
    !matches!(inputs, InputReader::MovementTouchdown(_)) || restored.same_retained_outputs(direct)
}

#[cfg(test)]
mod tests;
