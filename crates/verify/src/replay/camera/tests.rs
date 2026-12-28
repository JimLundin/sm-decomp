use super::{Observation, expected, initial, seed, validate_step};
use crate::replay::compare::{CompareFault, compare};
use crate::replay::tests::FixtureWram;

#[test]
fn seed_keeps_distinct_view_and_remembered_fractions() {
    let wram = FixtureWram::blank()
        .word(0x090f, 11)
        .word(0x0913, 13)
        .word(0x0b12, 17)
        .word(0x0b16, 19)
        .word(0x0da8, 23)
        .bytes();
    let camera = seed(&wram).unwrap();
    assert_eq!(initial(&camera), expected(&wram).unwrap());
    let moved = FixtureWram::from_bytes(wram).word(0x0913, 29).bytes();
    let observed = expected(&moved).unwrap();
    let fraction = Observation::quantity("camera.view.y.fraction", 29);
    assert_ne!(
        observed.iter().position(|row| row == &fraction),
        None,
        "{fraction:?} must be observed"
    );
    let played = initial(&camera);
    assert_eq!(
        compare(&observed, &played),
        Err(CompareFault::Difference(
            "camera.view.y.fraction".to_owned()
        ))
    );
    let missing = Vec::from_iter(
        played
            .into_iter()
            .filter(|field| field.field != "camera.view.y.fraction"),
    );
    assert_eq!(
        compare(&observed, &missing),
        Err(CompareFault::MissingActual(
            "camera.view.y.fraction".to_owned()
        ))
    );
}
#[test]
fn changing_borrowed_producer_rejects_but_camera_outputs_do_not_admit_inputs() {
    let prior = FixtureWram::blank().word(0x0998, 8).bytes();
    let current = FixtureWram::from_bytes(prior.clone())
        .word(0x05b6, 1)
        .word(0x0911, 37)
        .word(0x0b14, 41)
        .bytes();
    assert_eq!(
        validate_step(&prior, &current).err(),
        None,
        "validate_step(&prior, &current) must be accepted"
    );
    let moved = FixtureWram::from_bytes(current).word(0x0af6, 43).bytes();
    assert_eq!(
        validate_step(&prior, &moved),
        Err(super::unsupported(
            "camera unchanged borrowed movement and room producers"
        ))
    );
    assert_eq!(
        expected(&[]),
        Err(crate::replay::data_failure(None, "camera record word"))
    );
}
