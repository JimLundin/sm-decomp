use super::{Observation, expected, initial, seed, validate_step};
use crate::replay::compare::{CompareFault, compare};
use crate::replay::tests::write_word;

#[test]
fn seed_keeps_distinct_view_and_remembered_fractions() {
    let mut wram = Vec::from_iter(std::iter::repeat_n(0, 0x20000));
    for (at, value) in [
        (0x090f, 11),
        (0x0913, 13),
        (0x0b12, 17),
        (0x0b16, 19),
        (0x0da8, 23),
    ] {
        write_word(&mut wram, at, value);
    }
    let camera = seed(&wram).unwrap();
    assert_eq!(initial(&camera), expected(&wram).unwrap());
    write_word(&mut wram, 0x0913, 29);
    let observed = expected(&wram).unwrap();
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
    let mut prior = Vec::from_iter(std::iter::repeat_n(0, 0x20000));
    write_word(&mut prior, 0x0998, 8);
    let mut current = prior.clone();
    write_word(&mut current, 0x05b6, 1);
    write_word(&mut current, 0x0911, 37);
    write_word(&mut current, 0x0b14, 41);
    assert_eq!(
        validate_step(&prior, &current).err(),
        None,
        "validate_step(&prior, &current) must be accepted"
    );
    write_word(&mut current, 0x0af6, 43);
    assert_eq!(
        validate_step(&prior, &current),
        Err(super::unsupported(
            "camera unchanged borrowed movement and room producers"
        ))
    );
    assert_eq!(
        expected(&[]),
        Err(crate::replay::data_failure(None, "camera record word"))
    );
}
