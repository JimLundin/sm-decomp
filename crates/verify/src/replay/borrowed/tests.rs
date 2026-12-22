use super::super::index::{Index, InputProvider};

const INDEX: &str = include_str!("../../../../../scenarios/replay/index.toml");

#[test]
fn qualifications_can_change_without_supplying_an_input() {
    let index = Index::parse(INDEX).unwrap();
    let mut case = index
        .cases
        .into_iter()
        .find(|case| case.inputs == InputProvider::NativeSearchInputs)
        .unwrap();
    case.qualifications.clear();
    case.borrowed[0].claim.clear();
    assert!(case.validate().is_ok());
    case.qualifications.push("moved".to_owned());
    let _ = case.borrowed.pop();
    assert!(case.validate().is_err());
}

#[test]
fn a_case_borrows_what_its_own_index_defines() {
    const OPERATION: &str = "native-audio-frame";
    let phases = |text: &str| -> Option<Vec<String>> {
        let index = Index::parse(text).ok()?;
        Some(
            index
                .cases
                .iter()
                .filter(|case| case.inputs == InputProvider::NativeFrameInputs)
                .flat_map(|case| case.borrowed.iter().map(|input| input.phase.clone()))
                .collect(),
        )
    };
    let committed = phases(INDEX).unwrap();
    assert!(committed.iter().any(|phase| phase == "per frame"));

    assert_eq!(
        index_with_operations_edited(|_, table| Some(table.to_owned())),
        INDEX
    );
    let other = index_with_operations_edited(|name, table| {
        Some(if name == OPERATION {
            table.replacen("phase = \"per frame\"", "phase = \"per field\"", 1)
        } else {
            table.to_owned()
        })
    });
    let selected = phases(&other).unwrap();
    assert_eq!(selected.len(), committed.len());
    assert!(selected.iter().any(|phase| phase == "per field"));
    assert!(!selected.iter().any(|phase| phase == "per frame"));

    let undefined = index_with_operations_edited(|name, table| {
        if name == OPERATION {
            None
        } else {
            Some(table.to_owned())
        }
    });
    assert!(Index::parse(&undefined).is_err());
    assert!(Index::parse(&index_with_operations_edited(|_, _| None)).is_err());
}

fn index_with_operations_edited(edit: impl Fn(&str, &str) -> Option<String>) -> String {
    let mut text = String::new();
    let mut operation: Option<(&str, String)> = None;
    for line in INDEX.split_inclusive('\n') {
        if line.starts_with('[') {
            text.extend(
                operation
                    .take()
                    .and_then(|(name, table)| edit(name, &table)),
            );
            operation = line
                .trim_end()
                .strip_prefix("[borrowed.")
                .and_then(|name| name.strip_suffix(']'))
                .map(|name| (name, String::new()));
        }
        match &mut operation {
            Some((_, table)) => table.push_str(line),
            None => text.push_str(line),
        }
    }
    if let Some((name, table)) = operation {
        text.extend(edit(name, &table));
    }
    text
}
