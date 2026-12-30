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
            Entry::Family(family) => Some(family),
            Entry::Other(_) => None,
        })
        .flatten()
        .map(|vector| vector.id.as_str())
        .collect();
    let cited: Vec<String> = SPEC
        .split("\n### ")
        .skip(1)
        .filter_map(|section| section.split_once('\n'))
        .filter(|&(_, body)| has_citing_line(body, &ids))
        .map(|(id, _)| String::from(id))
        .collect();
    vector_file::spec::check(SPEC, &cited)
}
fn has_citing_line(body: &str, ids: &BTreeSet<&str>) -> bool {
    body.lines()
        .filter_map(|line| line.strip_prefix("- checked: "))
        .any(|checked| checked.split(is_separator).any(|word| ids.contains(word)))
}
const fn is_separator(c: char) -> bool {
    !(c.is_ascii_alphanumeric() || c == '-')
}
