//! Exercise the supplied recorded and constructed draws through the public model.

use std::collections::BTreeMap;

use game_random::{RandomNumber, RandomSequence, advance_random};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    vector: Vec<Vector>,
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

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

fn vectors() -> Result<Vec<Vector>, Box<dyn std::error::Error>> {
    let vectors: Vectors = toml::from_str(&vector_file::read("game-random")?)?;
    Ok(vectors.vector)
}

#[test]
fn supplied_draws() -> Result<(), Box<dyn std::error::Error>> {
    let mut completed = BTreeMap::<String, RandomSequence>::new();
    for vector in vectors()? {
        let initial = match &vector.continues {
            Some(previous) => {
                let saved = *completed.get(previous).ok_or_else(|| {
                    format!("{}: continuation {previous} has not completed", vector.id)
                })?;
                // Draw both on the carried state and after a save and restore.
                let mut carried = saved;
                assert_draw(&vector, &mut carried);
                saved
            }
            None => vector.before,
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

fn assert_draw(vector: &Vector, sequence: &mut RandomSequence) {
    let id = &vector.id;
    assert_eq!(sequence.number, vector.before.number, "{id}: before.number");
    let drawn = advance_random(sequence);
    assert_eq!(sequence.number, vector.after.number, "{id}: after.number");
    assert_eq!(drawn, vector.drawn, "{id}: drawn");
}

#[test]
fn recorded_vectors_check_advance_random() -> Result<(), Box<dyn std::error::Error>> {
    let vectors = vectors()?;
    let name = "AdvanceRandom";
    let oracle_ids: Vec<_> = vectors
        .iter()
        .filter(|vector| {
            vector.source == Source::Recorded && vector.entries.iter().any(|entry| entry == name)
        })
        .map(|vector| vector.id.as_str())
        .collect();
    assert_eq!(
        oracle_ids,
        ["R-first", "R-adjacent"],
        "{name}: recorded oracle vectors"
    );
    for vector in &vectors {
        assert!(!vector.entries.is_empty(), "{} has no entries", vector.id);
    }
    Ok(())
}
