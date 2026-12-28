use serde::Deserialize;
use std::collections::BTreeSet;
use vector_file::spec::{Entry, entries};

#[derive(Deserialize)]
struct History {
    id: String,
    covers: Vec<String>,
}

impl History {
    fn unknown_rule(&self, rules: &BTreeSet<String>) -> Option<String> {
        self.covers
            .iter()
            .find(|id| !rules.contains(id.as_str()))
            .map(|id| format!("{} cites unknown rule {id}", self.id))
    }
}

#[derive(Deserialize)]
struct Loader {
    history: Vec<History>,
}

#[test]
fn each_screen_history_citation_names_a_rule_of_its_owners() -> Result<(), String> {
    const ROOM_LOADER_TEXT: &str =
        include_str!("../../../docs/behaviours/world/world-room-loader.md");
    const WORLD_BLOCKS_TEXT: &str = include_str!("../../../docs/behaviours/world/world-blocks.md");
    const WORLD_CAMERA_TEXT: &str = include_str!("../../../docs/behaviours/world/world-camera.md");
    let rules: BTreeSet<String> = [ROOM_LOADER_TEXT, WORLD_BLOCKS_TEXT, WORLD_CAMERA_TEXT]
        .into_iter()
        .map(entries)
        .collect::<Result<Vec<Vec<Entry>>, String>>()?
        .into_iter()
        .flatten()
        .map(|entry| entry.id)
        .collect();
    let cases: Loader = vector_file::load("world-room-loader")?;
    match cases
        .history
        .iter()
        .find_map(|row| row.unknown_rule(&rules))
    {
        Some(error) => Err(error),
        None => Ok(()),
    }
}
