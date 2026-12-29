use super::super::index::{Borrowed, Case, CaseId, Index, IndexFault, InputProvider};

const INDEX: &str = include_str!("../../../../../scenarios/replay/index.toml");
const AUDIO_OPERATION: &str = "native-audio-frame";
const AUDIO_REFERENCE: &str = r#"operation = "native-audio-frame""#;
const AUDIO_FIELDS: &str = r#"fields = ["frame.offers", "frame.cadence"]"#;
const REVERSED_FIELDS: &str = r#"fields = ["frame.cadence", "frame.offers"]"#;

#[test]
fn qualifications_can_change_without_supplying_an_input() {
    let index = Index::parse(INDEX).unwrap();
    let found = index
        .cases
        .into_iter()
        .find(|case| case.inputs == InputProvider::NativeSearchInputs)
        .unwrap();
    let (first, rest) = found.borrowed.split_first().unwrap();
    let unclaimed = Case {
        qualifications: Vec::new(),
        borrowed: std::iter::once(Borrowed {
            claim: String::new(),
            ..first.clone()
        })
        .chain(rest.iter().cloned())
        .collect(),
        ..found.clone()
    };
    assert_eq!(unclaimed.validate(), Ok(()));
    let moved = Case {
        qualifications: Vec::from(["moved".to_owned()]),
        borrowed: unclaimed
            .borrowed
            .split_last()
            .map(|(_, kept)| kept.to_vec())
            .unwrap_or_default(),
        ..unclaimed.clone()
    };
    assert_eq!(moved.validate(), Err(IndexFault::InvalidCase(moved.id)),);
}

fn phases(text: &str) -> Option<Vec<String>> {
    let index = Index::parse(text).ok()?;
    Some(
        index
            .cases
            .iter()
            .filter(|case| case.inputs == InputProvider::NativeFrameInputs)
            .flat_map(|case| case.borrowed.iter().map(|input| input.phase.clone()))
            .collect(),
    )
}

fn per_field_audio(name: &str, table: &str) -> String {
    if name == AUDIO_OPERATION {
        table.replacen("phase = \"per frame\"", "phase = \"per field\"", 1)
    } else {
        table.to_owned()
    }
}

fn without_audio(name: &str, table: &str) -> Option<String> {
    if name == AUDIO_OPERATION {
        None
    } else {
        Some(table.to_owned())
    }
}

#[test]
fn a_case_borrows_what_its_own_index_defines() {
    let committed = phases(INDEX).unwrap();
    assert_ne!(
        committed.iter().position(|phase| phase == "per frame"),
        None,
        "the committed phases must include \"per frame\""
    );

    assert_eq!(
        index_with_operations_edited(|_, table| Some(table.to_owned())),
        INDEX
    );
    let other = index_with_operations_edited(|name, table| Some(per_field_audio(name, table)));
    let selected = phases(&other).unwrap();
    assert_eq!(selected.len(), committed.len());
    assert_ne!(
        selected.iter().position(|phase| phase == "per field"),
        None,
        "the selected phases must include \"per field\""
    );
    assert_eq!(
        selected.iter().position(|phase| phase == "per frame"),
        None,
        "the selected phases must not include \"per frame\""
    );

    let undefined = index_with_operations_edited(without_audio);
    assert_ne!(
        Index::parse(&undefined).err(),
        None,
        "Index::parse(&undefined) must be refused"
    );
    assert_ne!(
        Index::parse(&index_with_operations_edited(|_, _| None)).err(),
        None,
        "an index without operations must be refused"
    );
}

const AUDIO_INPUT: &str = r#"dependency = "audio.offers-and-cadence"
provider = "pinned-native-capture"
phase = "per frame""#;

fn published(fields: &str) -> String {
    INDEX.replacen(AUDIO_REFERENCE, &format!("{AUDIO_INPUT}\n{fields}"), 1)
}

#[test]
fn borrowed_field_sets_ignore_order_and_refuse_duplicates() {
    const DUPLICATE: &str = r#"fields = ["frame.offers", "frame.offers"]"#;
    const UNRELATED: &str = r#"fields = ["frame.offers", "other"]"#;

    assert_valid(&published(REVERSED_FIELDS));
    assert_invalid_audio(&published(UNRELATED));
    assert_invalid_audio(&published(DUPLICATE));
    assert_invalid_audio(&INDEX.replacen(AUDIO_FIELDS, DUPLICATE, 1));
    assert_invalid_audio(&published(UNRELATED).replacen(AUDIO_FIELDS, DUPLICATE, 1));
}

fn with_second_operation(original: &str, replacement: &str) -> String {
    index_with_operations_edited(|name, table| {
        Some(if name == AUDIO_OPERATION {
            let second = table
                .replacen(AUDIO_OPERATION, "second-audio-frame", 1)
                .replacen(original, replacement, 1);
            format!("{table}{second}")
        } else {
            table.to_owned()
        })
    })
}

#[test]
fn each_required_operation_has_one_distinct_supplier() {
    const SECOND_REFERENCE: &str = r#"operation = "second-audio-frame""#;
    let supply_second = |index: &str, second: &str| {
        index.replace(
            AUDIO_REFERENCE,
            &format!("{second}\n[[case.borrowed]]\n{AUDIO_REFERENCE}"),
        )
    };

    for (first, second) in [
        (AUDIO_FIELDS, r#"fields = ["frame.offers"]"#),
        (
            r#"provider = "pinned-native-capture""#,
            r#"provider = "second-provider""#,
        ),
        (r#"phase = "per frame""#, r#"phase = "after frame""#),
        (
            r#"dependency = "audio.offers-and-cadence""#,
            r#"dependency = "audio.other""#,
        ),
    ] {
        let distinct = with_second_operation(first, second);
        assert_valid(&supply_second(&distinct, SECOND_REFERENCE));
        assert_invalid_audio(&distinct);
        assert_invalid_audio(&supply_second(&distinct, AUDIO_REFERENCE));
    }

    let ambiguous = with_second_operation(AUDIO_FIELDS, REVERSED_FIELDS);
    assert_invalid_audio(&supply_second(&ambiguous, SECOND_REFERENCE));
    assert_invalid_audio(&supply_second(
        &ambiguous,
        r#"dependency = "unrelated"
provider = "unrelated"
fields = ["other"]
phase = "unrelated""#,
    ));
}

fn assert_valid(source: &str) {
    assert_eq!(
        Index::parse(source).err(),
        None,
        "the index must be accepted"
    );
}

fn assert_invalid_audio(source: &str) {
    assert_eq!(
        Index::parse(source).unwrap_err(),
        IndexFault::InvalidCase(CaseId("audio/native-control".into())),
    );
}

fn index_with_operations_edited(edit: impl Fn(&str, &str) -> Option<String>) -> String {
    INDEX
        .match_indices("\n[")
        .map(|(at, _)| at.saturating_add(1))
        .chain([INDEX.len()])
        .scan(0, |from, to| Some(std::mem::replace(from, to)..to))
        .map(|section| INDEX.get(section).expect("a section of the index"))
        .filter_map(|section| match operation_name(section) {
            Some(name) => edit(name, section),
            None => Some(section.to_owned()),
        })
        .collect()
}

fn operation_name(section: &str) -> Option<&str> {
    section
        .split_inclusive('\n')
        .next()?
        .trim_end()
        .strip_prefix("[borrowed.")?
        .strip_suffix(']')
}
