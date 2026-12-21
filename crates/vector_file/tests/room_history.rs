use serde::Deserialize;
use std::collections::BTreeSet;
use vector_file::spec::entries;

#[derive(Deserialize)]
struct History {
    id: String,
    covers: Vec<String>,
}

#[derive(Deserialize)]
struct Loader {
    history: Vec<History>,
}

#[test]
fn each_screen_history_citation_names_a_rule_of_its_owners() -> Result<(), String> {
    let mut rules = BTreeSet::new();
    for spec in [
        include_str!("../../../docs/behaviours/world/world-room-loader.md"),
        include_str!("../../../docs/behaviours/world/world-blocks.md"),
        include_str!("../../../docs/behaviours/world/world-camera.md"),
    ] {
        rules.extend(entries(spec)?.into_iter().map(|entry| entry.id));
    }
    let cases: Loader = vector_file::load("world-room-loader")?;
    for row in cases.history {
        if let Some(id) = row.covers.iter().find(|id| !rules.contains(*id)) {
            return Err(format!("{} cites unknown rule {id}", row.id));
        }
    }
    Ok(())
}
