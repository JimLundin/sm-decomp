use canonical::{DecodeError, from_bytes, from_raw_bytes, try_to_bytes};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

fn noncanonical<T>() -> DecodeError {
    DecodeError::NonCanonical {
        type_name: std::any::type_name::<T>(),
    }
}

#[derive(Serialize)]
struct Entry {
    key: u8,
    value: u8,
}

#[test]
fn a_map_refuses_unordered_keys() {
    type Map = BTreeMap<u8, u8>;
    let wire = try_to_bytes(&Vec::from([
        Entry { key: 2, value: 8 },
        Entry { key: 1, value: 7 },
    ]))
    .unwrap();
    assert_eq!(from_bytes::<Map>(&wire), Err(noncanonical::<Map>()));
}

#[test]
fn a_map_refuses_a_repeated_key_with_a_new_value() {
    type Map = BTreeMap<u8, u8>;
    let wire = try_to_bytes(&Vec::from([
        Entry { key: 1, value: 8 },
        Entry { key: 1, value: 7 },
    ]))
    .unwrap();
    assert_eq!(
        from_raw_bytes::<Map>(wire.as_slice()),
        Err(noncanonical::<Map>())
    );
}

#[test]
fn a_set_refuses_unordered_elements() {
    type Set = BTreeSet<u8>;
    let wire = try_to_bytes(&Vec::from([2_u8, 1])).unwrap();
    assert_eq!(from_bytes::<Set>(&wire), Err(noncanonical::<Set>()));
}

#[test]
fn a_set_refuses_three_identical_elements() {
    type Set = BTreeSet<u8>;
    let wire = try_to_bytes(&Vec::from([4_u8, 4, 4])).unwrap();
    assert_eq!(from_bytes::<Set>(&wire), Err(noncanonical::<Set>()));
}

#[test]
fn a_vector_preserves_repeated_elements() {
    let values = Vec::from([4_u8, 4, 4]);
    let wire = try_to_bytes(&values).unwrap();
    assert_eq!(from_bytes::<Vec<u8>>(&wire), Ok(values));
}

#[test]
fn numeric_keys_round_trip_when_little_endian_bytes_sort_in_reverse() {
    let values = BTreeMap::from([(1_u16, 4_u8), (256, 7)]);
    let wire = try_to_bytes(&values).unwrap();
    assert_eq!(from_bytes::<BTreeMap<u16, u8>>(&wire), Ok(values));
}

#[test]
fn a_type_cannot_silently_normalize_its_input() {
    #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(from = "u8")]
    struct LowNibble(u8);

    impl From<u8> for LowNibble {
        fn from(value: u8) -> Self {
            Self(value & 0x0f)
        }
    }

    assert_eq!(from_raw_bytes(&[0x0a]), Ok(LowNibble(10)));
    assert_eq!(
        from_raw_bytes::<LowNibble>(&[0xfa]),
        Err(noncanonical::<LowNibble>())
    );
}
