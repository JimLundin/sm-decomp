use std::collections::BTreeMap;

use serde::Deserialize;
use shared_random::{
    RandomNumber, RandomSequence, advance_random, power_on_random_reset, work_start_draw,
};

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    vector: Vec<Vector>,
    passage_work: Vec<PassageWork>,
    power_on_reset: Vec<PowerOn>,
    power_on_wait: Vec<PowerOn>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PassageWork {
    id: String,
    source: Source,
    entries: Vec<String>,
    before: RandomSequence,
    turn: PassageTurn,
    after: RandomSequence,
    continues: Option<String>,
}

#[derive(Deserialize)]
enum PassageTurn {
    StartWork,
    Continue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    entries: Vec<String>,
    before: RandomSequence,
    after: RandomSequence,
    drawn: RandomNumber,
    continues: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerOn {
    id: String,
    source: Source,
    entries: Vec<String>,
    before: RandomSequence,
    after: RandomSequence,
    continues: Option<String>,
}

#[derive(Clone, Copy)]
enum PowerOnTransition {
    Reset,
    Wait,
}

impl PowerOn {
    fn reset(
        completed: BTreeMap<String, RandomSequence>,
        vector: Self,
    ) -> Checked<BTreeMap<String, RandomSequence>> {
        vector.check_transition(completed, PowerOnTransition::Reset)
    }

    fn wait(
        completed: BTreeMap<String, RandomSequence>,
        vector: Self,
    ) -> Checked<BTreeMap<String, RandomSequence>> {
        vector.check_transition(completed, PowerOnTransition::Wait)
    }

    fn check_transition(
        self,
        mut completed: BTreeMap<String, RandomSequence>,
        transition: PowerOnTransition,
    ) -> Checked<BTreeMap<String, RandomSequence>> {
        let id = &self.id;
        assert_ne!(self.entries.len(), 0, "{id} has no entries");
        let initial = match &self.continues {
            None => self.before,
            Some(previous) => completed_continuation(&completed, id, previous)?,
        };
        let sequence = toml::from_str(&toml::to_string(&initial)?)?;
        assert_eq!(sequence, self.before, "{id}: before");
        let next_sequence = match transition {
            PowerOnTransition::Reset => power_on_random_reset(),
            PowerOnTransition::Wait => sequence,
        };
        assert_eq!(next_sequence, self.after, "{id}: after");
        register_completed(&mut completed, self.id, next_sequence);
        Ok(completed)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

fn is_recorded_for(source: Source, entries: &[String], name: &str) -> bool {
    source == Source::Recorded && entries.iter().any(|entry| entry == name)
}

fn all_vectors() -> Checked<Vectors> {
    Ok(toml::from_str(&vector_file::read("shared-random")?)?)
}

#[test]
fn passage_work_frames() -> Checked<()> {
    let passages = all_vectors()?.passage_work;
    let count = passages.len();
    let completed = passages
        .into_iter()
        .try_fold(BTreeMap::new(), with_passage)?;
    assert_eq!(completed.len(), count, "every passage completes");
    Ok(())
}

fn with_passage(
    mut completed: BTreeMap<String, RandomSequence>,
    work: PassageWork,
) -> Checked<BTreeMap<String, RandomSequence>> {
    let id = &work.id;
    assert_ne!(work.entries.len(), 0, "{id} has no entries");
    assert_eq!(work.source, Source::Constructed, "{id}: source");
    if let Some(previous) = &work.continues {
        let saved = completed_continuation(&completed, id, previous)?;
        assert_eq!(saved, work.before, "{id}: before continues {previous}");
    }
    let mut sequence: RandomSequence = toml::from_str(&toml::to_string(&work.before)?)?;
    if matches!(work.turn, PassageTurn::StartWork) {
        let drawn = work_start_draw(&mut sequence);
        assert_eq!(drawn, sequence.number, "{id}: drawn");
    }
    assert_eq!(sequence, work.after, "{id}: after");
    register_completed(&mut completed, work.id, sequence);
    Ok(completed)
}

#[test]
fn supplied_draws() -> Checked<()> {
    let vectors = all_vectors()?;
    let reset = vectors
        .power_on_reset
        .into_iter()
        .try_fold(BTreeMap::new(), PowerOn::reset)?;
    let waited = vectors
        .power_on_wait
        .into_iter()
        .try_fold(reset, PowerOn::wait)?;
    let _ = vectors.vector.into_iter().try_fold(waited, with_draw)?;
    Ok(())
}

fn with_draw(
    mut completed: BTreeMap<String, RandomSequence>,
    vector: Vector,
) -> Checked<BTreeMap<String, RandomSequence>> {
    let initial = match &vector.continues {
        None => vector.before,
        Some(previous) => {
            let saved = completed_continuation(&completed, &vector.id, previous)?;
            let mut carried = saved;
            assert_draw(&vector, &mut carried);
            saved
        }
    };
    let mut sequence = toml::from_str(&toml::to_string(&initial)?)?;
    assert_draw(&vector, &mut sequence);
    register_completed(&mut completed, vector.id, sequence);
    Ok(completed)
}

fn register_completed(
    completed: &mut BTreeMap<String, RandomSequence>,
    id: String,
    sequence: RandomSequence,
) {
    assert_eq!(completed.insert(id, sequence), None, "duplicate vector ID");
}

fn completed_continuation(
    completed: &BTreeMap<String, RandomSequence>,
    id: &str,
    previous: &str,
) -> Result<RandomSequence, String> {
    completed
        .get(previous)
        .copied()
        .ok_or_else(|| format!("{id}: continuation {previous} has not completed"))
}

fn assert_draw(vector: &Vector, sequence: &mut RandomSequence) {
    let id = &vector.id;
    assert_eq!(sequence.number, vector.before.number, "{id}: before.number");
    let drawn = advance_random(sequence);
    assert_eq!(sequence.number, vector.after.number, "{id}: after.number");
    assert_eq!(drawn, vector.drawn, "{id}: drawn");
}

const ADVANCE_ORACLE_IDS: [&str; 6] = [
    "R-first",
    "R-adjacent",
    "R-power-on-first-draw",
    "R-power-on-title-load-draw",
    "R-power-on-title-load-completes",
    "R-power-on-title-following-draw",
];

#[test]
fn recorded_vectors_check_reset_and_advance() -> Checked<()> {
    let vectors = all_vectors()?;
    let name = "PowerOnRandomReset";
    let oracle_ids: Vec<&str> = vectors
        .power_on_reset
        .iter()
        .filter(|vector| is_recorded_for(vector.source, &vector.entries, name))
        .map(|vector| vector.id.as_str())
        .collect();
    assert_eq!(
        oracle_ids,
        ["R-power-on-reset"],
        "{name}: recorded oracle vectors"
    );

    let entry_name = "AdvanceRandom";
    let expected_ids: Vec<&str> = vectors
        .vector
        .iter()
        .filter(|vector| is_recorded_for(vector.source, &vector.entries, entry_name))
        .map(|vector| vector.id.as_str())
        .collect();
    assert_eq!(
        expected_ids, ADVANCE_ORACLE_IDS,
        "{entry_name}: recorded oracle vectors"
    );
    for vector in &vectors.vector {
        assert_ne!(vector.entries.len(), 0, "{} has no entries", vector.id);
    }
    Ok(())
}
