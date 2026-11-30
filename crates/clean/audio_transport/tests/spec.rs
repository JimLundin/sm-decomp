//! The spec's entries are the catalogue, and its vectors check them as it says. Its `checked:`
//! lines name vector ids, so a vector cites an entry whose line names its id.

use std::collections::BTreeSet;

const SPEC: &str = include_str!("../../../../docs/behaviours/audio-transport.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let vectors: toml::Table =
        toml::from_str(&vector_file::read("audio-transport")?).map_err(|e| e.to_string())?;
    let ids: BTreeSet<&str> = vectors
        .values()
        .filter_map(toml::Value::as_array)
        .flatten()
        .filter_map(|vector| vector.get("id").and_then(toml::Value::as_str))
        .collect();
    let mut cited = Vec::new();
    let mut entry = None;
    for line in SPEC.lines() {
        if let Some(id) = line.strip_prefix("### ") {
            entry = Some(id);
        } else if let (Some(id), Some(checked)) = (entry, line.strip_prefix("- checked: ")) {
            let mut words = checked.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
            if words.any(|word| ids.contains(word)) {
                cited.push(id);
            }
        }
    }
    vector_file::spec::check(SPEC, &cited)
}
