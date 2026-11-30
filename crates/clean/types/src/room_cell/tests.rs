//! The room-cell indices: each admits its own bounds and refuses the rest with the shared
//! `OutOfRange`, naming the number and those bounds.

use super::*;
use crate::bounded::OutOfRange;

#[test]
fn a_door_place_admits_0_to_127() {
    assert_eq!(DoorPlace::new(0).map(DoorPlace::get), Some(0));
    assert_eq!(DoorPlace::try_from(127).map(u8::from), Ok(127));
    assert_eq!(
        DoorPlace::try_from(128),
        Err(OutOfRange {
            number: 128,
            min: 0,
            max: 127
        })
    );
}

#[test]
fn a_shape_number_admits_one_number_for_each_of_the_rooms_shapes() {
    let count = u8::try_from(SHAPE_COUNT).expect("the count is a byte");
    assert_eq!(ShapeNumber::new(0).map(ShapeNumber::get), Some(0));
    assert_eq!(ShapeNumber::try_from(count - 1).map(u8::from), Ok(31));
    assert_eq!(
        ShapeNumber::try_from(count),
        Err(OutOfRange {
            number: 32,
            min: 0,
            max: 31
        })
    );
}

#[test]
fn shape_numbers_keep_their_numeric_order() {
    assert!(ShapeNumber::new(3) < ShapeNumber::new(30));
}
