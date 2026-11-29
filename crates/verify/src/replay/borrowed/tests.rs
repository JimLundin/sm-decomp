use super::super::index::{Index, InputProvider};

#[test]
fn qualifications_can_change_without_supplying_an_input() {
    let index = Index::parse(include_str!("../../../../../scenarios/replay/index.toml")).unwrap();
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
