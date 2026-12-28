use std::collections::BTreeMap;

use serde::Deserialize;
use shared_random::{
    RandomNumber, RandomSequence, advance_random, power_on_random_reset, work_start_draw,
};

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
    fn check_transition(
        self,
        completed: &mut BTreeMap<String, RandomSequence>,
        transition: PowerOnTransition,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let id = &self.id;
        assert_ne!(self.entries.len(), 0, "{id} has no entries");
        let initial = match &self.continues {
            None => self.before,
            Some(previous) => completed_continuation(completed, id, previous)?,
        };
        let sequence = toml::from_str(&toml::to_string(&initial)?)?;
        assert_eq!(sequence, self.before, "{id}: before");
        let next_sequence = match transition {
            PowerOnTransition::Reset => power_on_random_reset(),
            PowerOnTransition::Wait => sequence,
        };
        assert_eq!(next_sequence, self.after, "{id}: after");
        register_completed(completed, self.id, next_sequence);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

fn all_vectors() -> Result<Vectors, Box<dyn std::error::Error>> {
    Ok(toml::from_str(&vector_file::read("shared-random")?)?)
}

#[test]
fn passage_work_frames() {
    let mut completed = BTreeMap::<String, RandomSequence>::new();
    for work in all_vectors()
        .expect("read the shared random vectors")
        .passage_work
    {
        let id = &work.id;
        assert_ne!(work.entries.len(), 0, "{id} has no entries");
        assert_eq!(work.source, Source::Constructed, "{id}: source");
        if let Some(previous) = &work.continues {
            let saved = completed_continuation(&completed, id, previous).unwrap();
            assert_eq!(saved, work.before, "{id}: before continues {previous}");
        }
        let mut sequence: RandomSequence =
            toml::from_str(&toml::to_string(&work.before).expect("save the sequence"))
                .expect("restore the sequence");
        if matches!(work.turn, PassageTurn::StartWork) {
            let drawn = work_start_draw(&mut sequence);
            assert_eq!(drawn, sequence.number, "{id}: drawn");
        }
        assert_eq!(sequence, work.after, "{id}: after");
        register_completed(&mut completed, work.id, sequence);
    }
}

#[test]
fn supplied_draws() {
    let mut completed = BTreeMap::<String, RandomSequence>::new();
    let vectors = all_vectors().expect("read the shared random vectors");
    for vector in vectors.power_on_reset {
        vector
            .check_transition(&mut completed, PowerOnTransition::Reset)
            .expect("a reset vector holds");
    }
    for vector in vectors.power_on_wait {
        vector
            .check_transition(&mut completed, PowerOnTransition::Wait)
            .expect("a wait vector holds");
    }
    for vector in vectors.vector {
        let initial = match &vector.continues {
            None => vector.before,
            Some(previous) => {
                let saved = completed_continuation(&completed, &vector.id, previous).unwrap();
                let mut carried = saved;
                assert_draw(&vector, &mut carried);
                saved
            }
        };
        let mut sequence = toml::from_str(&toml::to_string(&initial).expect("save the sequence"))
            .expect("restore the sequence");
        assert_draw(&vector, &mut sequence);
        register_completed(&mut completed, vector.id, sequence);
    }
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

fn has_entry(entries: &[String], name: &str) -> bool {
    entries.iter().any(|entry| entry == name)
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
fn recorded_vectors_check_reset_and_advance() {
    let vectors = all_vectors().expect("read the shared random vectors");
    let name = "PowerOnRandomReset";
    let oracle_ids: Vec<&str> = vectors
        .power_on_reset
        .iter()
        .filter(|vector| vector.source == Source::Recorded && has_entry(&vector.entries, name))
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
        .filter(|vector| {
            vector.source == Source::Recorded && has_entry(&vector.entries, entry_name)
        })
        .map(|vector| vector.id.as_str())
        .collect();
    assert_eq!(
        expected_ids, ADVANCE_ORACLE_IDS,
        "{entry_name}: recorded oracle vectors"
    );
    for vector in &vectors.vector {
        assert_ne!(vector.entries.len(), 0, "{} has no entries", vector.id);
    }
}
