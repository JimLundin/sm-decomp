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
    use super::{Row, played_rows, recorded_rows};

    let rows = [Row::new("picture", 0, |state: &[&'static str; 1]| {
        state.first().copied()
    })];
    let encode = |name: &str, picture: Option<&str>| Observation::encoded(name, &picture).unwrap();
    let record = ["visible"];
    let recorded = recorded_rows(
        &rows,
        |index| Ok::<_, CompareFault>(record.get(*index).copied()),
        encode,
    )
    .unwrap();
    let played = played_rows(&rows, &["visible"], encode);
    assert_eq!(
        recorded,
        [Observation::encoded("picture", &Some("visible")).unwrap()]
    );
    assert_eq!(compare(&recorded, &played), Ok(()));
    let hidden = played_rows(&rows, &["hidden"], encode);
    assert_eq!(
        compare(&recorded, &hidden),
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

    let empty = Observation::encoded("picture", &()).unwrap();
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
