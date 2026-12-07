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
    case.borrowed.pop();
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

    let mut other: toml::Table = toml::from_str(INDEX).unwrap();
    other["borrowed"][OPERATION]["phase"] = "per field".into();
    let selected = phases(&toml::to_string(&other).unwrap()).unwrap();
    assert_eq!(selected.len(), committed.len());
    assert!(selected.iter().any(|phase| phase == "per field"));
    assert!(!selected.iter().any(|phase| phase == "per frame"));

    let mut undefined = other.clone();
    undefined["borrowed"]
        .as_table_mut()
        .unwrap()
        .remove(OPERATION)
        .unwrap();
    assert!(Index::parse(&toml::to_string(&undefined).unwrap()).is_err());
    other.remove("borrowed").unwrap();
    assert!(Index::parse(&toml::to_string(&other).unwrap()).is_err());
}
