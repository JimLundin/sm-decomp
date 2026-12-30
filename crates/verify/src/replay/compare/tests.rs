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

#[test]
fn observation_rows_can_compare_encoded_facts() {
    let recorded = [Observation::encoded("picture", &Some("visible")).unwrap()];
    let played = [Observation::encoded("picture", &Some("visible")).unwrap()];
    let changed = [Observation::encoded("picture", &Some("hidden")).unwrap()];
    let [picture] = &recorded;
    assert_eq!(picture.field, "picture");
    assert_eq!(picture.bytes, b"\x0c\0\0\0\x01\x07\0\0\0visible");
    let [hidden] = &changed;
    assert_eq!(hidden.bytes, b"\x0b\0\0\0\x01\x06\0\0\0hidden");
    assert_eq!(compare(&recorded, &played), Ok(()));
    assert_eq!(
        compare(&recorded, &changed),
        Err(CompareFault::Difference("picture".to_owned()))
    );
}

#[test]
fn a_rejected_encoding_cannot_match_a_valid_empty_observation() {
    use crate::replay::result::Outcome;

    #[derive(serde::Serialize)]
    struct Projection {
        written: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        skipped: Option<u8>,
    }

    let empty = Observation::encoded("picture", &[0_u8; 0]).unwrap();
    assert_eq!(empty.bytes, 0_u32.to_le_bytes());
    let refused = Projection {
        written: 1,
        skipped: None,
    };
    assert_eq!(
        Observation::encoded("picture", &refused),
        Err(Outcome::DataFailure {
            cut: None,
            source: "canonical encoding of picture".to_owned(),
        })
    );
}
