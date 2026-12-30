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

#[test]
fn an_entry_is_a_heading_with_a_kind_line() {
    let expected = Vec::from([
        Entry {
            id: "DoorOpens".into(),
            summary: "The door opens when she shoots it, and stays open.".into(),
            kinds: Vec::from([Kind::Mechanic]),
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
        Entry {
            id: "LateFrame".into(),
            summary: "The frame after a load is late.".into(),
            kinds: Vec::from([Kind::Mechanic, Kind::Quirk]),
            switch: Switch::Parameter,
            checked: Checked::OriginalOnly,
        },
        Entry {
            id: "SoundCue".into(),
            summary: "A cue plays.".into(),
            kinds: Vec::from([Kind::Timing, Kind::Output]),
            switch: Switch::Fixed,
            checked: Checked::ByVectors,
        },
    ]);
    assert_eq!(entries(SPEC), Ok(expected));
}

#[test]
fn every_entry_checked_by_vectors_cited_passes() {
    assert_eq!(check(SPEC, &names(&["DoorOpens", "SoundCue"])), Ok(()));
}

#[test]
fn an_entry_no_vector_cites_fails() {
    let error = check(SPEC, &names(&["DoorOpens"])).unwrap_err();
    assert_eq!(
        error,
        "SoundCue: checked by vectors, but no vector cites it"
    );
}

#[test]
fn a_cited_name_the_spec_lacks_fails() {
    let error = check(SPEC, &names(&["DoorOpens", "SoundCue", "DoorCloses"])).unwrap_err();
    assert_eq!(
        error,
        "DoorCloses: a vector cites it, but the spec has no such entry"
    );
}

#[test]
fn a_kind_word_outside_the_five_fails() {
    let spec = SPEC.replace("- kind: timing, output", "- kind: timing, handoff");
    let error = check(&spec, &names(&["DoorOpens", "SoundCue"])).unwrap_err();
    assert_ne!(
        error.find("SoundCue: `kind: timing, handoff` is outside"),
        None,
        "{error}"
    );
}

#[test]
fn a_missing_switch_line_fails() {
    let spec = SPEC.replace("- switch: Fixed\n", "");
    let error = check(&spec, &names(&["DoorOpens", "SoundCue"])).unwrap_err();
    assert_ne!(
        error.strip_suffix("SoundCue: no `- switch:` line"),
        None,
        "{error}"
    );
}

#[test]
fn a_repeated_id_fails() {
    let spec = SPEC.replace("### SoundCue", "### DoorOpens");
    let error = check(&spec, &names(&["DoorOpens"])).unwrap_err();
    assert_ne!(
        error.find("DoorOpens: repeats the entry at line 10"),
        None,
        "{error}"
    );
}

#[test]
fn a_checked_line_outside_the_schema_fails() {
    let spec = SPEC.replace("- checked: constructed.", "- checked: harness (S1).");
    let error = entries(&spec).unwrap_err();
    assert_ne!(
        error.find("SoundCue: `checked: harness (S1).` is outside"),
        None,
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
        Ok(Vec::from([
            "DoorOpens".into(),
            "LateFrame".into(),
            "SoundCue".into()
        ]))
    );
}

#[test]
fn entries_that_are_not_names_are_refused() {
    assert_eq!(cited("[[vector]]\nentries = \"DoorOpens\"\n").ok(), None);
}

#[test]
fn citation_scanning_refuses_boolean_values() {
    for input in [
        "field = true",
        "[[vector]]\nentries = [false]",
        "[[vector]]\n[vector.start]\nfield = [true]",
        "entries = { ignored = [true] }",
    ] {
        assert_eq!(cited(input).ok(), None, "{input}");
    }
    assert_eq!(cited("entries = { ignored = [1] }"), Ok(Vec::new()));
}

fn names(ids: &[&str]) -> Vec<String> {
    ids.iter().copied().map(String::from).collect()
}
