//! The room-cell indices: each admits its own bounds, refuses the rest with the shared
//! `OutOfRange`, converts to and from its byte and saves as that byte alone.

use serde::de::IntoDeserializer;
use serde::de::value::Error;

use super::*;
use crate::bounded::OutOfRange;

/// `number` loaded as a `T` from a saved byte.
fn load_byte<T: for<'de> Deserialize<'de>>(number: u8) -> Result<T, Error> {
    T::deserialize(number.into_deserializer())
}

#[test]
fn a_door_place_admits_0_to_127() {
    assert_eq!(DoorPlace::new(0).map(DoorPlace::get), Some(0));
    assert_eq!(DoorPlace::new(127).map(DoorPlace::get), Some(127));
    assert_eq!(DoorPlace::new(128), None);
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
fn a_shape_number_admits_0_to_31() {
    assert_eq!(ShapeNumber::new(0).map(ShapeNumber::get), Some(0));
    assert_eq!(ShapeNumber::new(31), Some(ShapeNumber::LAST));
    assert_eq!(ShapeNumber::new(32), None);
    assert_eq!(ShapeNumber::try_from(5).map(u8::from), Ok(5));
    assert_eq!(
        ShapeNumber::try_from(32),
        Err(OutOfRange {
            number: 32,
            min: 0,
            max: 31
        })
    );
}

#[test]
fn a_refusal_says_the_number_and_its_bounds() {
    let refused = |error: OutOfRange| error.to_string();
    assert_eq!(
        DoorPlace::try_from(200).map_err(refused),
        Err("200 lies outside its range, 0 to 127".to_owned())
    );
    assert_eq!(
        ShapeNumber::try_from(32).map_err(refused),
        Err("32 lies outside its range, 0 to 31".to_owned())
    );
}

#[test]
fn the_last_shape_is_the_last_of_the_rooms_shapes() {
    assert_eq!(usize::from(ShapeNumber::LAST.get()) + 1, SHAPE_COUNT);
    assert_eq!(u16::from(ShapeNumber::LAST.get()), LAST_SHAPE);
    assert_eq!(SHAPE_COUNT, 32);
    let count = u8::try_from(SHAPE_COUNT).expect("the count is a byte");
    assert!((0..count).all(|number| ShapeNumber::new(number).is_some()));
    assert_eq!(
        ShapeNumber::new(count),
        None,
        "the count itself names no shape"
    );
}

#[test]
fn shape_numbers_keep_their_numeric_order() {
    let shapes: Vec<ShapeNumber> = (0..=31).filter_map(ShapeNumber::new).collect();
    assert_eq!(shapes.len(), SHAPE_COUNT);
    assert!(shapes.is_sorted());
    assert!(ShapeNumber::new(3) < ShapeNumber::new(30));
}

#[test]
fn each_index_saves_as_its_one_byte_and_loads_through_its_bounds() {
    assert_eq!(load_byte::<DoorPlace>(127).ok(), DoorPlace::new(127));
    assert!(load_byte::<DoorPlace>(128).is_err());
    assert_eq!(load_byte::<ShapeNumber>(31).ok(), Some(ShapeNumber::LAST));
    assert!(load_byte::<ShapeNumber>(32).is_err());
}
