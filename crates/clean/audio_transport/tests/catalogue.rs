//! The catalogue checked against the spec (`docs/behaviours/audio-transport.md`): one entry per
//! spec entry, each with the spec's kind, and checked by the family of every vector its
//! `checked:` line cites.
#![expect(
    clippy::expect_used,
    reason = "Malformed invented vectors must fail loudly"
)]
#![expect(
    clippy::indexing_slicing,
    reason = "Fixture bounds are asserted by vector decoding"
)]
use audio_transport::*;
use std::collections::BTreeMap;
use toml::{Table, Value};
const SPEC: &str = include_str!("../../../../docs/behaviours/audio-transport.md");
/// Every vector family the file holds.
const FAMILIES: [&str; 15] = [
    "sender",
    "offer",
    "phrase",
    "ramp",
    "restart",
    "progress",
    "staged",
    "control",
    "effect",
    "inactive_ramp",
    "content_admission",
    "resident_reply",
    "effect_history",
    "effect_echo",
    "frame",
];
fn text<'a>(row: &'a Table, key: &str) -> &'a str {
    row.get(key).and_then(Value::as_str).expect(key)
}
fn array<'a>(row: &'a Table, key: &str) -> &'a [Value] {
    row.get(key).and_then(Value::as_array).expect(key)
}
fn table(value: &Value) -> &Table {
    value.as_table().expect("vector record")
}
/// Each spec entry's id and kind, and the vectors its `checked:` line cites.
fn spec_entries() -> Vec<(String, String, Vec<String>)> {
    let mut entries = Vec::new();
    let mut lines = SPEC.lines();
    while let Some(line) = lines.next() {
        let Some(id) = line.strip_prefix("- id: `") else {
            continue;
        };
        let id = id.trim_end_matches("`.").to_owned();
        let kind = lines
            .next()
            .and_then(|l| l.strip_prefix("- kind: "))
            .expect("kind line");
        let checked = lines
            .find(|l| l.starts_with("- checked: "))
            .expect("checked line");
        let cited = checked
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .filter(|w| {
                w.len() > 2 && w.as_bytes()[1] == b'-' && w.as_bytes()[0].is_ascii_uppercase()
            })
            .map(str::to_owned)
            .collect();
        entries.push((id, kind.trim_end_matches('.').to_owned(), cited));
    }
    entries
}
#[test]
fn catalogue_matches_the_spec_one_for_one() {
    let root: Table =
        toml::from_str(&vector_file::read("audio-transport").unwrap()).expect("vectors");
    let family_of: BTreeMap<String, &str> = FAMILIES
        .iter()
        .flat_map(|family| {
            array(&root, family)
                .iter()
                .map(|v| (text(table(v), "id").to_owned(), *family))
        })
        .collect();
    let entries = spec_entries();
    let catalogue = audio_transport::catalogue::catalogue();
    assert_eq!(entries.len(), 13);
    assert_eq!(catalogue.len(), entries.len());
    for (id, behaviour) in &catalogue {
        let name = format!("{id:?}");
        let (_, kind, cited) = entries
            .iter()
            .find(|(spec_id, _, _)| *spec_id == name)
            .expect("every catalogue entry is a spec entry");
        assert_eq!(&format!("{:?}", behaviour.kind), kind, "{name} kind");
        assert_eq!(behaviour.switch, catalogue::Switch::Fixed, "{name} switch");
        for vector in cited {
            let family = family_of
                .get(vector)
                .expect("every cited vector is supplied");
            assert!(
                behaviour.checked_by.contains(family),
                "{name} is checked by {family}"
            );
        }
        for family in behaviour.checked_by {
            assert!(FAMILIES.contains(family), "{name} names a supplied family");
            assert_ne!(array(&root, family).len(), 0, "{name} family has vectors");
        }
    }
}
