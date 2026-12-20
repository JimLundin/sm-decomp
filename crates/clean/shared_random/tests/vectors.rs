use std::collections::BTreeMap;
use std::convert::identity;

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
    #[serde(rename = "work_begun")]
    turn: PassageTurn,
    after: RandomSequence,
    continues: Option<String>,
}

#[derive(Deserialize)]
#[serde(from = "bool")]
enum PassageTurn {
    StartWork,
    Continue,
}

impl From<bool> for PassageTurn {
    fn from(work_begun: bool) -> Self {
        if work_begun {
            Self::StartWork
        } else {
            Self::Continue
        }
    }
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

impl PowerOn {
    fn check_transition(
        self,
        completed: &mut BTreeMap<String, RandomSequence>,
        transition: impl FnOnce(RandomSequence) -> RandomSequence,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let id = &self.id;
        assert!(!self.entries.is_empty(), "{id} has no entries");
        let initial = match &self.continues {
            None => self.before,
            Some(previous) => completed_continuation(completed, id, previous)?,
        };
        let sequence = toml::from_str(&toml::to_string(&initial)?)?;
        assert_eq!(sequence, self.before, "{id}: before");
        let sequence = transition(sequence);
        assert_eq!(sequence, self.after, "{id}: after");
        assert!(
            completed.insert(self.id, sequence).is_none(),
            "duplicate vector ID"
        );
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
fn passage_work_frames() -> Result<(), Box<dyn std::error::Error>> {
    let mut completed = BTreeMap::<String, RandomSequence>::new();
    for work in all_vectors()?.passage_work {
        let id = &work.id;
        assert!(!work.entries.is_empty(), "{id} has no entries");
        assert_eq!(work.source, Source::Constructed, "{id}: source");
        if let Some(previous) = &work.continues {
            let saved = completed
                .get(previous)
                .ok_or_else(|| format!("{id}: continuation {previous} has not completed"))?;
            assert_eq!(*saved, work.before, "{id}: before continues {previous}");
        }
        let mut sequence: RandomSequence = toml::from_str(&toml::to_string(&work.before)?)?;
        if matches!(work.turn, PassageTurn::StartWork) {
            let drawn = work_start_draw(&mut sequence);
            assert_eq!(drawn, sequence.number, "{id}: drawn");
        }
        assert_eq!(sequence, work.after, "{id}: after");
        assert!(
            completed.insert(work.id, sequence).is_none(),
            "duplicate vector ID"
        );
    }
    Ok(())
}

#[test]
fn supplied_draws() -> Result<(), Box<dyn std::error::Error>> {
    let mut completed = BTreeMap::<String, RandomSequence>::new();
    let vectors = all_vectors()?;
    for vector in vectors.power_on_reset {
        vector.check_transition(&mut completed, |_| power_on_random_reset())?;
    }
    for vector in vectors.power_on_wait {
        vector.check_transition(&mut completed, identity)?;
    }
    for vector in vectors.vector {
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
        assert!(
            completed.insert(vector.id, sequence).is_none(),
            "duplicate vector ID"
        );
    }
    Ok(())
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

#[test]
fn recorded_vectors_check_reset_and_advance() -> Result<(), Box<dyn std::error::Error>> {
    let vectors = all_vectors()?;
    let name = "PowerOnRandomReset";
    let oracle_ids: Vec<_> = vectors
        .power_on_reset
        .iter()
        .filter(|vector| {
            vector.source == Source::Recorded && vector.entries.iter().any(|entry| entry == name)
        })
        .map(|vector| vector.id.as_str())
        .collect();
    assert_eq!(
        oracle_ids,
        ["R-power-on-reset"],
        "{name}: recorded oracle vectors"
    );

    let name = "AdvanceRandom";
    let oracle_ids: Vec<_> = vectors
        .vector
        .iter()
        .filter(|vector| {
            vector.source == Source::Recorded && vector.entries.iter().any(|entry| entry == name)
        })
        .map(|vector| vector.id.as_str())
        .collect();
    assert_eq!(
        oracle_ids,
        [
            "R-first",
            "R-adjacent",
            "R-power-on-first-draw",
            "R-power-on-title-load-draw",
            "R-power-on-title-load-completes",
            "R-power-on-title-following-draw",
        ],
        "{name}: recorded oracle vectors"
    );
    for vector in &vectors.vector {
        assert!(!vector.entries.is_empty(), "{} has no entries", vector.id);
    }
    Ok(())
}
