use std::collections::HashMap;
use std::error::Error;

use serde::Deserialize;
use session::play_time::{Clock, PlayTime, QualifiedOpportunity};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vectors {
    vector: vector_file::NonEmpty<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    entries: Vec<String>,
    before: PlayTime,
    after: PlayTime,
    continues: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[test]
fn play_time_vectors() -> Result<(), Box<dyn Error>> {
    let vectors: Vectors = toml::from_str(&vector_file::read("play-time")?)?;
    let mut completed = HashMap::new();

    for vector in vectors.vector {
        let id = &vector.id;
        let [entry] = vector.entries.as_slice() else {
            return Err(format!("{id}: expected one behaviour entry").into());
        };
        if entry != "PlayTimeAdvance" {
            return Err(format!("{id}: unknown behaviour {entry}").into());
        }
        let mut clock = start_clock(&vector, &completed)?;
        assert_eq!(clock.time(), vector.before, "{id}: starting time");
        assert_eq!(
            clock.advance(QualifiedOpportunity),
            vector.after,
            "{id}: advance result"
        );
        assert_eq!(clock.time(), vector.after, "{id}: retained time");
        assert_eq!(
            completed.insert(vector.id, clock.time()),
            None,
            "duplicate vector id"
        );
        if vector.source == Source::Recorded {
            assert_eq!(
                vector.before.frames.get().saturating_add(1),
                vector.after.frames.get()
            );
        }
    }

    Ok(())
}

fn start_clock(
    vector: &Vector,
    completed: &HashMap<String, PlayTime>,
) -> Result<Clock, Box<dyn Error>> {
    match &vector.continues {
        Some(previous) => {
            let snapshot = completed
                .get(previous)
                .ok_or_else(|| format!("{}: no completed vector {previous}", vector.id))?;
            let saved = toml::to_string(snapshot)?;
            Ok(Clock::restore(toml::from_str(&saved)?))
        }
        None => {
            let mut clock = Clock::restore(vector.after);
            clock.set(vector.before);
            Ok(clock)
        }
    }
}
