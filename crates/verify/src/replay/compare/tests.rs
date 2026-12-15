use super::{CompareFault, Observation, compare};

#[test]
fn declared_observations_match_by_name_with_additional_actual_fields() {
    let expected = [
        Observation::quantity("position.x", 4),
        Observation::quantity("position.y", 8),
    ];
    let actual = [
        Observation::quantity("position.y", 8),
        Observation::quantity("velocity.x", 2),
        Observation::quantity("position.x", 4),
    ];
    assert_eq!(compare(&expected, &actual), Ok(()));
}

#[test]
fn first_difference_and_absent_observation_fail_by_identity() {
    let expected = [
        Observation::quantity("position.x", 4),
        Observation::quantity("position.y", 8),
    ];
    let actual = [
        Observation::quantity("position.x", 5),
        Observation::quantity("position.y", 9),
    ];
    assert_eq!(
        compare(&expected, &actual),
        Err(CompareFault::Difference("position.x".to_owned()))
    );
    assert_eq!(
        compare(&expected, &[]),
        Err(CompareFault::MissingActual("position.x".to_owned()))
    );
    assert_eq!(compare(&[], &actual), Err(CompareFault::EmptyExpected));
}

#[test]
fn duplicate_actual_fields_fail_only_when_expected() {
    let position = Observation::quantity("position.x", 4);
    let velocity = Observation::quantity("velocity.x", 2);
    let actual = [position.clone(), velocity.clone(), position.clone()];
    assert_eq!(compare(&[velocity], &actual), Ok(()));
    assert_eq!(
        compare(&[position], &actual),
        Err(CompareFault::DuplicateField("position.x".to_owned()))
    );
}
