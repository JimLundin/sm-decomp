#![cfg(test)]

use std::collections::HashMap;

use serde::Deserialize;
use session::play_time::{Clock, PlayOpportunity, PlayTime};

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
fn play_time_vectors() {
    let text = vector_file::read("play-time").expect("the play time vectors read");
    let vectors: Vectors = toml::from_str(&text).expect("the play time vectors parse");
    let _ = vectors.vector.into_iter().fold(HashMap::new(), run_vector);
}

fn run_vector(
    mut completed: HashMap<String, PlayTime>,
    vector: Vector,
) -> HashMap<String, PlayTime> {
    let id = &vector.id;
    assert_eq!(
        vector.entries,
        ["PlayTimeAdvance"],
        "{id}: expected the one behaviour entry PlayTimeAdvance"
    );
    let mut clock = start_clock(&vector, &completed);
    assert_eq!(clock.time(), vector.before, "{id}: starting time");
    assert_eq!(
        clock.advance(PlayOpportunity::Qualified),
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
    completed
}

fn start_clock(vector: &Vector, completed: &HashMap<String, PlayTime>) -> Clock {
    match &vector.continues {
        Some(previous) => {
            let found = completed.get(previous);
            assert_ne!(found, None, "{}: no completed vector {previous}", vector.id);
            let snapshot = found.expect("a completed vector");
            let saved = toml::to_string(snapshot).expect("a play time saves");
            Clock::restore(toml::from_str(&saved).expect("a saved play time reads"))
        }
        None => {
            let mut clock = Clock::restore(vector.after);
            clock.set(vector.before);
            clock
        }
    }
}
