use std::collections::BTreeMap;

use super::compare::Observation;
use super::index::{Case, Checkpoints};
use super::readers::{
    ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader, Projection,
};
use super::result::Outcome;
use super::{append_digest, compared, data_failure};
use game::production::{
    Production, ProductionContent, ProductionRules, SaveFault, SavedProduction,
};

fn save_cut(production: &Production, cut: u64) -> Result<SavedProduction, Outcome> {
    production
        .save()
        .map_err(|SaveFault::Unsupported(scope)| Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!(
                "checkpoint codec for {}",
                crate::replay::failure_text(&scope)
            ),
        })
}

fn count(counter: &mut usize, amount: usize) -> Result<(), Outcome> {
    *counter = counter
        .checked_add(amount)
        .ok_or_else(|| data_failure(None, "receipt count range"))?;
    Ok(())
}

pub(super) struct CutReader<'a> {
    pub(super) case: &'a Case,
    pub(super) inputs: &'a mut InputReader,
    pub(super) expected: &'a mut ExpectedReader,
}

impl CutReader<'_> {
    pub(super) fn execute(
        &mut self,
        production: &mut Production,
        actual: &mut ActualReader,
        cut: u64,
    ) -> Result<ExpectedCut, Outcome> {
        let output = self
            .inputs
            .advance(production, cut)
            .map_err(|outcome| at_cut(outcome, cut))?;
        let observed = actual.accept(
            self.inputs,
            Projection {
                production,
                outputs: output,
                cut,
            },
        )?;
        let expected = self
            .expected
            .read(self.case, cut)
            .map_err(|outcome| at_cut(outcome, cut))?;
        compared(cut, &expected.fields, &observed)?;
        Ok(expected)
    }
}

fn at_cut(outcome: Outcome, current: u64) -> Outcome {
    match outcome {
        Outcome::Unsupported { cut, dependency } => Outcome::Unsupported {
            cut: cut.or(Some(current)),
            dependency,
        },
        Outcome::DataFailure { cut, source } => Outcome::DataFailure {
            cut: cut.or(Some(current)),
            source,
        },
        Outcome::Difference { cut, field } => Outcome::Difference { cut, field },
        Outcome::CheckpointFailure { cut } => Outcome::CheckpointFailure { cut },
        Outcome::Pass => Outcome::Pass,
    }
}

#[derive(Default)]
pub(super) struct Receipt {
    pub(super) counts: super::result::Counts,
    digest: Vec<u8>,
}

pub(super) struct Continuations<S>(Vec<(u64, S)>);

impl<S> Continuations<S> {
    pub(super) const fn new() -> Self {
        Self(Vec::new())
    }

    pub(super) fn check(
        &mut self,
        origin: u64,
        restored: S,
        mut compare: impl FnMut(u64, &mut S) -> Result<(), Outcome>,
    ) -> Result<(), Outcome> {
        self.0.push((origin, restored));
        for (saved_cut, continuation) in &mut self.0 {
            compare(*saved_cut, continuation)?;
        }
        Ok(())
    }

    pub(super) fn finish(self, result: &mut Receipt) -> Result<(), Outcome> {
        result.restored(self.0.len())
    }
}

impl Receipt {
    pub(super) fn restored(&mut self, amount: usize) -> Result<(), Outcome> {
        count(&mut self.counts.restorations, amount)
    }

    pub(super) fn pending(&mut self) -> Result<(), Outcome> {
        count(&mut self.counts.pending_boundaries, 1)
    }

    pub(super) fn resumed(&mut self) -> Result<(), Outcome> {
        count(&mut self.counts.pending_restorations, 1)
    }

    pub(super) fn published(&mut self) -> Result<(), Outcome> {
        count(&mut self.counts.publications, 1)
    }

    pub(super) fn digest(&self) -> String {
        if self.digest.is_empty() {
            String::new()
        } else {
            crate::lock::Sha256::of(&self.digest).to_string()
        }
    }

    pub(super) fn record(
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
        append_digest(&mut self.digest, cut, &expected.fields);
        Ok(())
    }
}

pub(super) fn run(
    case: &Case,
    admitted: AdmittedCase,
    result: &mut Receipt,
) -> Result<(), Outcome> {
    if admitted.schedule.last() != Some(&case.end.cut_inclusive) {
        return Err(data_failure(None, "complete declared comparison schedule"));
    }
    let AdmittedCase {
        mut production,
        mut actual,
        content,
        rules,
        mut inputs,
        expected: mut expectation,
        schedule,
    } = admitted;
    let origin = origin_checkpoint(case, &inputs, &production, &actual)?;
    let mut reader = CutReader {
        case,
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
        let null = actual.held(&production, *cut)?;
        let expected = match reader.execute(&mut production, &mut actual, *cut) {
            Ok(compared) => compared,
            Err(outcome @ Outcome::Unsupported { .. }) if !checkpoints.saved.is_empty() => {
                stop = Some((*cut, outcome));
                break;
            }
            Err(outcome) => return Err(outcome),
        };
        result.record(&expected, &null, *cut)?;
        if case.checkpoints == Checkpoints::Required {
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
            content: &content,
            rules: &rules,
            production: &production,
            actual: &actual,
            schedule: &schedule,
        },
        &checkpoints.saved,
        stop.as_ref(),
        result,
    )?;
    if let Some((_, outcome)) = stop {
        return Err(outcome);
    }
    Ok(())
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
    content: &'a ProductionContent,
    rules: &'a ProductionRules,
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
    stop: Option<&(u64, Outcome)>,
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
    stop: Option<&'a (u64, Outcome)>,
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
    let (start, saved, projection) = checkpoint;
    let failed = Outcome::CheckpointFailure { cut: *start };
    let mut restored = Restored {
        production: Production::restore(saved, proof.content.clone(), proof.rules.clone())
            .map_err(|_| failed.clone())?,
        actual: projection.clone(),
    };
    let write = pending_write(&restored.production);
    let compared_suffix = proof
        .schedule
        .iter()
        .filter(|cut| *cut > start)
        .take_while(|cut| !matches!(suffix.stop, Some((end, _)) if *cut == end));
    let mut later = suffix
        .checkpoints
        .iter()
        .enumerate()
        .skip(suffix.index.saturating_add(1))
        .peekable();
    let boundary_failure = suffix.stop.map(|_| &failed);
    for cut in compared_suffix {
        compared_restoration(proof, &mut restored, *cut, boundary_failure)?;
        if let Some((ordinal, next)) = later.next_if(|(_, (at, _, _))| at == cut)
            && let Some(write) = joined_checkpoint(proof, &mut restored, next)
        {
            joined.insert(ordinal, write);
        }
    }
    check_boundary(proof, &mut restored, suffix.stop, &failed)?;
    if restored.production.state() != proof.production.state()
        || !touchdown_outputs_hold(proof.reader.inputs, &restored.actual, proof.actual)
    {
        return Err(failed);
    }
    Ok(write)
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
    if let Some(failed) = boundary_failure {
        resumed.map_err(|_| failed.clone())?;
    } else {
        resumed?;
    }
    Ok(())
}

fn joined_checkpoint(
    proof: &CheckpointProof<'_, '_>,
    restored: &mut Restored,
    checkpoint: &CutCheckpoint,
) -> Option<SaveWrite> {
    let (_, next_save, next_actual) = checkpoint;
    if &restored.actual != next_actual {
        return None;
    }
    let next = Production::restore(next_save, proof.content.clone(), proof.rules.clone()).ok()?;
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
    stop: Option<&(u64, Outcome)>,
    failed: &Outcome,
) -> Result<(), Outcome> {
    let Some((cut, direct_outcome)) = stop else {
        return Ok(());
    };
    let resumed = proof
        .reader
        .execute(&mut restored.production, &mut restored.actual, *cut);
    if resumed.as_ref().err() != Some(direct_outcome)
        || &restored.production != proof.production
        || !restored.actual.same_retained_outputs(proof.actual)
    {
        return Err(failed.clone());
    }
    Ok(())
}

fn credit_restoration(result: &mut Receipt, write: SaveWrite) -> Result<(), Outcome> {
    if write == SaveWrite::Pending {
        result.resumed()?;
    }
    result.restored(1)
}

fn pending_write(production: &Production) -> SaveWrite {
    use game::state::owned::OwnedState;
    let OwnedState::Blackout(state) = production.state() else {
        return SaveWrite::Settled;
    };
    if matches!(
        state.owners.files.cartridge.pending,
        ::save_files::PendingAction::Write { .. }
    ) {
        SaveWrite::Pending
    } else {
        SaveWrite::Settled
    }
}

type CutCheckpoint = (u64, SavedProduction, ActualReader);

fn capture_checkpoint(
    production: &Production,
    actual: &ActualReader,
    cut: u64,
) -> Result<CutCheckpoint, Outcome> {
    Ok((cut, save_cut(production, cut)?, actual.clone()))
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
        || (case.inputs == InputProvider::PrecedingCutMovementInputs
            && case.declares(&super::movement::NAMES, super::movement::LANDING_FLOOR)?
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
