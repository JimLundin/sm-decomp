use std::fs;
use std::path::Path;

use super::{Checked, Entry, Kind, Switch, check, cited, entries};

const SPEC: &str = "\
# A domain

## Header

### Quantities
A section: its heading has no kind line.

- switch: none.

### DoorOpens
- summary: The door opens when she shoots it,
  and stays open.
- kind: Mechanic.
- switch: none.
- checked: oracle (R-door).
- a shot → the door opens [R-door].

### LateFrame
- kind: **mechanic and Quirk**
- summary: The frame after a load is late.
- switch: **Parameter**, the delay (`late_frames`).
- checked: original only (no record reaches it).

```text
### NotAnEntry
- kind: mechanic
```

### SoundCue
- summary: A cue plays.
- kind: timing, output
- switch: Fixed
- checked: constructed.
";

fn entry(id: &str, summary: &str, kinds: &[Kind], switch: Switch, checked: Checked) -> Entry {
    Entry {
        id: id.to_owned(),
        summary: summary.to_owned(),
        kinds: kinds.to_vec(),
        switch,
        checked,
    }
}

#[test]
fn an_entry_is_a_heading_with_a_kind_line() {
    let expected = vec![
        entry(
            "DoorOpens",
            "The door opens when she shoots it, and stays open.",
            &[Kind::Mechanic],
            Switch::Fixed,
            Checked::ByVectors,
        ),
        entry(
            "LateFrame",
            "The frame after a load is late.",
            &[Kind::Mechanic, Kind::Quirk],
            Switch::Parameter,
            Checked::OriginalOnly,
        ),
        entry(
            "SoundCue",
            "A cue plays.",
            &[Kind::Timing, Kind::Output],
            Switch::Fixed,
            Checked::ByVectors,
        ),
    ];
    assert_eq!(entries(SPEC), Ok(expected));
}

#[test]
fn every_entry_checked_by_vectors_cited_passes() {
    assert_eq!(check(SPEC, &["DoorOpens", "SoundCue"]), Ok(()));
}

#[test]
fn an_entry_no_vector_cites_fails() {
    let error = check(SPEC, &["DoorOpens"]).unwrap_err();
    assert_eq!(
        error,
        "SoundCue: checked by vectors, but no vector cites it"
    );
}

#[test]
fn a_cited_name_the_spec_lacks_fails() {
    let error = check(SPEC, &["DoorOpens", "SoundCue", "DoorCloses"]).unwrap_err();
    assert_eq!(
        error,
        "DoorCloses: a vector cites it, but the spec has no such entry"
    );
}

#[test]
fn a_kind_word_outside_the_five_fails() {
    let spec = SPEC.replace("- kind: timing, output", "- kind: timing, handoff");
    let error = check(&spec, &["DoorOpens", "SoundCue"]).unwrap_err();
    assert!(
        error.contains("SoundCue: `kind: timing, handoff` is outside"),
        "{error}"
    );
}

#[test]
fn a_missing_switch_line_fails() {
    let spec = SPEC.replace("- switch: Fixed\n", "");
    let error = check(&spec, &["DoorOpens", "SoundCue"]).unwrap_err();
    assert!(error.ends_with("SoundCue: no `- switch:` line"), "{error}");
}

#[test]
fn a_repeated_id_fails() {
    let spec = SPEC.replace("### SoundCue", "### DoorOpens");
    let error = check(&spec, &["DoorOpens"]).unwrap_err();
    assert!(
        error.contains("DoorOpens: repeats the entry at line 10"),
        "{error}"
    );
}

#[test]
fn a_checked_line_outside_the_schema_fails() {
    let spec = SPEC.replace("- checked: constructed.", "- checked: harness (S1).");
    let error = entries(&spec).unwrap_err();
    assert!(
        error.contains("SoundCue: `checked: harness (S1).` is outside"),
        "{error}"
    );
}

#[test]
fn the_entries_of_every_array_of_tables_are_cited() {
    let vectors = r#"
        note = "no entries here"

        [[vector]]
        entries = ["DoorOpens", "SoundCue"]

        [[vector]]
        entries = ["DoorOpens"]

        [colours]
        [[colours.history]]
        entries = ["LateFrame"]
    "#;
    assert_eq!(
        cited(vectors),
        Ok(vec![
            "DoorOpens".into(),
            "LateFrame".into(),
            "SoundCue".into()
        ])
    );
}

#[test]
fn entries_that_are_not_names_are_refused() {
    assert!(cited("[[vector]]\nentries = \"DoorOpens\"\n").is_err());
}

#[test]
fn every_behaviour_spec_reads() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folder = root.join("docs/behaviours");
    let in_the_repository = root.join("crates/verify/Cargo.toml").is_file();
    let a_review_export_without_specs = !folder.is_dir() && !in_the_repository;
    if a_review_export_without_specs {
        return;
    }
    let mut read = 0_usize;
    for file in fs::read_dir(&folder).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name
            .strip_suffix(".md")
            .is_none_or(|domain| domain.contains('.'))
        {
            continue;
        }
        let found = entries(&fs::read_to_string(&path).unwrap());
        assert!(found.is_ok(), "{name}: {}", found.unwrap_err());
        read += usize::from(!found.unwrap().is_empty());
    }
    assert!(read > 0, "no spec with entries in {}", folder.display());
}
