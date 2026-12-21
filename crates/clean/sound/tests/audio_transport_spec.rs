use serde::Deserialize;
use serde::de::IgnoredAny;
use std::collections::{BTreeMap, BTreeSet};

const SPEC: &str = include_str!("../../../../docs/behaviours/audio/audio-transport.md");

#[derive(Deserialize)]
struct Named {
    id: String,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Family(Vec<Named>),
    Other(IgnoredAny),
}
#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let vectors: BTreeMap<String, Entry> =
        toml::from_str(&vector_file::read("audio-transport")?).map_err(|e| e.to_string())?;
    let ids: BTreeSet<&str> = vectors
        .values()
        .filter_map(|entry| match entry {
            Entry::Family(vectors) => Some(vectors),
            Entry::Other(_) => None,
        })
        .flatten()
        .map(|vector| vector.id.as_str())
        .collect();
    let mut cited = Vec::new();
    let mut entry = None;
    for line in SPEC.lines() {
        if let Some(id) = line.strip_prefix("### ") {
            entry = Some(id);
            continue;
        }
        let (Some(id), Some(checked)) = (entry, line.strip_prefix("- checked: ")) else {
            continue;
        };
        let mut words = checked.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
        if words.any(|word| ids.contains(word)) {
            cited.push(id);
        }
    }
    vector_file::spec::check(SPEC, &cited)
}
