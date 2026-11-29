//! The sole carried-state comparison loop, also used for every saved continuation.

use super::compare::Observation;
use super::index::Case;
use super::readers::{ActualReader, AdmittedCase, ExpectedCut, ExpectedReader, InputReader};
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
            dependency: format!("checkpoint codec for {scope:?}"),
        })
}

fn count(counter: &mut usize, amount: usize) -> Result<(), Outcome> {
    *counter = counter
        .checked_add(amount)
        .ok_or_else(|| data_failure(None, "receipt count range"))?;
    Ok(())
}

#[cfg(test)]
pub(super) fn execute(
    case: &Case,
    inputs: &InputReader,
    expected: &ExpectedReader,
    production: &mut game::production::Production,
    actual: &mut ActualReader,
    cut: u64,
) -> Result<ExpectedCut, Outcome> {
    CutReader {
        case,
        inputs,
        expected,
    }
    .execute(production, actual, cut)
}

struct CutReader<'a> {
    case: &'a Case,
    inputs: &'a InputReader,
    expected: &'a ExpectedReader,
}

impl CutReader<'_> {
    fn execute(
        &self,
        production: &mut Production,
        actual: &mut ActualReader,
        cut: u64,
    ) -> Result<ExpectedCut, Outcome> {
        let output = self
            .inputs
            .advance(production, cut)
            .map_err(|outcome| at_cut(outcome, cut))?;
        let observed = actual.accept(self.inputs, production, output, cut)?;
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
        inputs,
        expected: expectation,
        schedule,
    } = admitted;
    let reader = CutReader {
        case,
        inputs: &inputs,
        expected: &expectation,
    };
    let mut checkpoints = Vec::new();
    let mut origin = origin_checkpoint(case, &inputs, &production, &actual)?;
    if matches!(actual, ActualReader::StandingBody) {
        // Restore the admitted picture, then every nonterminal continuation.
        checkpoints.extend(origin.take());
    }
    let mut stop = None;
    for cut in &schedule {
        let null = actual.held(&production, *cut)?;
        let expected = match reader.execute(&mut production, &mut actual, *cut) {
            Ok(compared) => compared,
            Err(outcome @ Outcome::Unsupported { .. }) if !checkpoints.is_empty() => {
                stop = Some((*cut, outcome));
                break;
            }
            Err(outcome) => return Err(outcome),
        };
        result.record(&expected, &null, *cut)?;
        if case.checkpoints {
            if pending_write(&production) {
                result.pending()?;
            }
            if checkpoints.len() < schedule.len() {
                // A one-opportunity floor witness resumes across the actual advance.
                checkpoints.push(
                    origin
                        .take()
                        .map_or_else(|| capture_checkpoint(&production, &actual, *cut), Ok)?,
                );
            }
        }
    }
    verify_checkpoints(
        CheckpointProof {
            reader: &reader,
            content: &content,
            rules: &rules,
            production: &production,
            actual: &actual,
            schedule: &schedule,
        },
        &checkpoints,
        stop.as_ref(),
        result,
    )?;
    if let Some((_, outcome)) = stop {
        return Err(outcome);
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct CheckpointProof<'a> {
    reader: &'a CutReader<'a>,
    content: &'a ProductionContent,
    rules: &'a ProductionRules,
    production: &'a Production,
    actual: &'a ActualReader,
    schedule: &'a [u64],
}

fn verify_checkpoints(
    proof: CheckpointProof<'_>,
    checkpoints: &[CutCheckpoint],
    stop: Option<&(u64, Outcome)>,
    result: &mut Receipt,
) -> Result<(), Outcome> {
    let CheckpointProof {
        reader,
        content,
        rules,
        production,
        actual,
        schedule,
    } = proof;
    let mut joined = std::collections::BTreeMap::new();
    for (index, (start, saved, projection)) in checkpoints.iter().enumerate() {
        if let Some(pending) = joined.remove(&index) {
            credit_restoration(result, pending)?;
            continue;
        }
        let mut restored_actual = projection.clone();
        let failed = Outcome::CheckpointFailure { cut: *start };
        let mut restored = Production::restore(saved, content.clone(), rules.clone())
            .map_err(|_| failed.clone())?;
        let pending_save = pending_write(&restored);
        let compared_suffix = schedule
            .iter()
            .filter(|cut| *cut > start)
            .take_while(|cut| stop.is_none_or(|(end, _)| *cut != end));
        let mut later = checkpoints
            .iter()
            .enumerate()
            .skip(index.saturating_add(1))
            .peekable();
        for cut in compared_suffix {
            let resumed = reader.execute(&mut restored, &mut restored_actual, *cut);
            if stop.is_some() {
                resumed.map_err(|_| failed.clone())?;
            } else {
                resumed?;
            }
            if let Some((ordinal, (_, next_save, next_actual))) =
                later.next_if(|(_, (at, _, _))| at == cut)
                && &restored_actual == next_actual
                && let Ok(next) = Production::restore(next_save, content.clone(), rules.clone())
                && next == restored
            {
                joined.insert(ordinal, pending_write(&next));
                restored = next;
                restored_actual = next_actual.clone();
            }
        }
        if let Some((cut, direct_outcome)) = stop {
            let resumed = reader.execute(&mut restored, &mut restored_actual, *cut);
            if resumed.as_ref().err() != Some(direct_outcome)
                || &restored != production
                || !restored_actual.same_retained_outputs(actual)
            {
                return Err(failed);
            }
        }
        if restored.state() != production.state()
            || !touchdown_outputs_hold(reader.inputs, &restored_actual, actual)
        {
            return Err(failed);
        }
        credit_restoration(result, pending_save)?;
    }
    Ok(())
}

fn credit_restoration(result: &mut Receipt, pending: bool) -> Result<(), Outcome> {
    if pending {
        result.resumed()?;
    }
    result.restored(1)
}

fn pending_write(production: &Production) -> bool {
    use game::state::owned::OwnedState;
    let cartridge = if let OwnedState::SaveFiles(state) = production.state() {
        &state.cartridge
    } else if let OwnedState::Blackout(state) = production.state() {
        &state.owners.0.files.cartridge
    } else {
        return false;
    };
    matches!(
        cartridge.pending,
        types::save_files::PendingAction::Write { .. }
    )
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
    if !case.checkpoints {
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
