use canonical::{
    DecodeError, IdentityBytes, from_bytes, from_raw_bytes, try_identity_bytes, try_to_bytes,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Speed(u16);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Vertical {
    Grounded,
    Rising(Speed),
    Falling { speed: Speed, since: u8 },
    Knocked(Speed, Direction),
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Enemy {
    health: u16,
    frozen: Option<u8>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Samus {
    x: i16,
    vertical: Vertical,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Marker;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct State {
    samus: Samus,
    enemies: [Enemy; 3],
    frames: Vec<Vertical>,
    marker: Marker,
}

fn with_byte(bytes: &[u8], at: usize, value: u8) -> Option<Vec<u8>> {
    let (head, tail) = bytes.split_at_checked(at)?;
    let (_, rest) = tail.split_first()?;
    Some([head, core::slice::from_ref(&value), rest].concat())
}

fn sample() -> State {
    State {
        samus: Samus {
            x: -2,
            vertical: Vertical::Falling {
                speed: Speed(0x0123),
                since: 4,
            },
        },
        enemies: [
            Enemy {
                health: 20,
                frozen: None,
            },
            Enemy {
                health: 30,
                frozen: Some(7),
            },
            Enemy {
                health: 0,
                frozen: None,
            },
        ],
        frames: Vec::from([
            Vertical::Grounded,
            Vertical::Rising(Speed(5)),
            Vertical::Knocked(Speed(9), Direction::Down),
        ]),
        marker: Marker,
    }
}

#[test]
fn round_trip_is_identity() {
    let state = sample();
    let encoded = try_to_bytes(&state).unwrap();
    assert_eq!(from_bytes::<State>(&encoded), Ok(state));
}

#[test]
fn a_box_is_transparent() {
    let state = sample();
    let restored: Box<State> = from_bytes(&try_to_bytes(&state).unwrap()).unwrap();
    assert_eq!(
        try_to_bytes(&restored).unwrap(),
        try_to_bytes(&state).unwrap()
    );
    assert_eq!(restored.as_ref(), &state);
}

#[test]
fn a_boxed_state_rejects_invalid_or_incomplete_bytes() {
    let mut bytes = try_to_bytes(&sample()).unwrap().into_vec();
    let _ = bytes.pop();
    assert_eq!(
        from_raw_bytes::<Box<State>>(&bytes),
        Err(DecodeError::UnexpectedEnd)
    );
    assert_eq!(
        from_raw_bytes::<Box<Samus>>(&[0, 0, 4]),
        Err(DecodeError::UnknownVariant {
            type_name: "Vertical",
            tag: 4,
        })
    );
}

#[test]
fn encoding_is_byte_exact() {
    let samus = Samus {
        x: -2,
        vertical: Vertical::Falling {
            speed: Speed(0x0123),
            since: 4,
        },
    };
    assert_eq!(
        try_to_bytes(&samus).unwrap().as_slice(),
        [0xfe, 0xff, 2, 0x23, 0x01, 4]
    );
    assert_eq!(
        try_to_bytes(&Vec::from([Some(Direction::Down), None]))
            .unwrap()
            .as_slice(),
        [2, 0, 0, 0, 1, 1, 0]
    );
    assert_eq!(try_to_bytes(&Marker).unwrap().as_slice(), []);
    assert_eq!(
        try_to_bytes(&std::marker::PhantomData::<u16>)
            .unwrap()
            .as_slice(),
        [0u8; 0]
    );
}

#[test]
fn identity_encodes_collection_lengths() {
    use std::collections::BTreeMap;

    #[derive(Serialize)]
    struct Collections<'a> {
        text: &'a str,
        units: Vec<()>,
        map: BTreeMap<u8, u8>,
    }

    let value = Collections {
        text: "a",
        units: vec![()],
        map: BTreeMap::from([(3_u8, 4_u8)]),
    };
    let expected = [
        1, 0, 0, 0, 0, 0, 0, 0, b'a', 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 3, 4,
    ];
    let encoded: IdentityBytes = try_identity_bytes(&value).unwrap();
    assert_eq!(encoded.as_slice(), expected);
}

#[test]
fn identity_keeps_high_variant_indices_distinct() {
    struct Variant(u32);

    impl Serialize for Variant {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_unit_variant("Variant", self.0, "Unit")
        }
    }

    let lower = Variant(255);
    let higher = Variant(256);
    assert_eq!(try_to_bytes(&lower).unwrap().as_slice(), [255]);
    assert_eq!(try_to_bytes(&higher).ok(), None);
    assert_eq!(
        try_identity_bytes(&lower).unwrap().as_slice(),
        [255, 0, 0, 0]
    );
    assert_eq!(
        try_identity_bytes(&higher).unwrap().as_slice(),
        [0, 1, 0, 0]
    );
}

#[cfg(target_pointer_width = "64")]
#[test]
fn checkpoint_refuses_overwide_collection_lengths() {
    use serde::ser::{SerializeMap, SerializeSeq};

    enum Collection {
        Sequence,
        Map,
    }

    impl Serialize for Collection {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let len = Some(0x1_0000_0000);
            match self {
                Self::Sequence => serializer.serialize_seq(len)?.end(),
                Self::Map => serializer.serialize_map(len)?.end(),
            }
        }
    }

    assert_eq!(try_to_bytes(&Collection::Sequence).ok(), None);
    assert_eq!(try_to_bytes(&Collection::Map).ok(), None);
}

#[cfg(not(target_pointer_width = "64"))]
#[test]
fn checkpoint_refuses_overwide_collection_lengths() {
    assert_ne!(u32::try_from(usize::MAX).ok(), None);
}

#[test]
fn decode_rejects_bad_bytes() {
    let unknown_vertical_tag = [4];
    assert_eq!(
        from_raw_bytes::<Vertical>(&unknown_vertical_tag),
        Err(DecodeError::UnknownVariant {
            type_name: "Vertical",
            tag: 4
        })
    );
    let incomplete_word = [1];
    assert_eq!(
        from_raw_bytes::<u16>(&incomplete_word),
        Err(DecodeError::UnexpectedEnd)
    );
    let byte_with_trailer = [1, 2];
    assert_eq!(
        from_raw_bytes::<u8>(&byte_with_trailer),
        Err(DecodeError::TrailingBytes(1))
    );
    let length_without_elements = [0xff, 0xff, 0xff, 0xff];
    assert_eq!(
        from_raw_bytes::<Vec<u8>>(&length_without_elements),
        Err(DecodeError::UnexpectedEnd)
    );
}

#[test]
fn booleans_are_refused() {
    assert_eq!(try_to_bytes(&false).ok(), None);
    assert_eq!(try_to_bytes(&true).ok(), None);
    assert_eq!(try_identity_bytes(&false).ok(), None);
    assert_eq!(try_identity_bytes(&true).ok(), None);
    for byte in [0, 1, 2] {
        assert_eq!(
            from_raw_bytes::<bool>(&[byte]),
            Err(DecodeError::BooleanUnsupported)
        );
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Lift {
    floor: Floor,
    phase: Phase,
    riders: Vec<u16>,
    waiting: Option<Call>,
    lights: [Lamp; 3],
    load: Load,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Load {
    correction: i8,
    weight: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Floor(u8);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
enum Phase {
    Parked,
    Moving(Direction),
    Doors { doors: Doors, wait: u16 },
    Stuck(Floor, Option<Call>),
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Lamp {
    Dark,
    Lit,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Doors {
    Closed,
    Open,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Direction {
    Up,
    Down,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Call {
    from: Floor,
    to: Floor,
    urgent: Urgency,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Urgency {
    Routine,
    Fire,
}

const fn parked() -> Lift {
    Lift {
        floor: Floor(0),
        phase: Phase::Parked,
        riders: Vec::new(),
        waiting: None,
        lights: [Lamp::Dark; 3],
        load: Load {
            correction: 0,
            weight: 0,
        },
    }
}

fn busy() -> Lift {
    Lift {
        floor: Floor(3),
        phase: Phase::Doors {
            doors: Doors::Open,
            wait: 0x1234,
        },
        riders: Vec::from([7, 0xbeef]),
        waiting: Some(Call {
            from: Floor(1),
            to: Floor(9),
            urgent: Urgency::Fire,
        }),
        lights: [Lamp::Lit, Lamp::Dark, Lamp::Lit],
        load: Load {
            correction: -2,
            weight: 0x0102_0304,
        },
    }
}

#[test]
fn every_form_of_a_state_encodes_by_the_rules_and_decodes_back() {
    let encoding = try_to_bytes(&busy()).unwrap();
    let fields = [
        Vec::from([3_u8]),
        Vec::from([2, 1, 0x34, 0x12]),
        Vec::from([2, 0, 0, 0, 7, 0, 0xef, 0xbe]),
        Vec::from([1, 1, 9, 1]),
        Vec::from([1, 0, 1]),
        Vec::from([0xfe, 4, 3, 2, 1]),
    ];
    let expected = fields.concat();
    assert_eq!(encoding.as_slice(), expected);
    assert_eq!(from_bytes::<Lift>(&encoding), Ok(busy()));
    let parked = parked();
    assert_eq!(from_bytes(&try_to_bytes(&parked).unwrap()), Ok(parked));
}

#[test]
fn bytes_that_dont_hold_the_state_are_refused_by_the_codecs_errors() {
    const PHASE_TAG: usize = 1;
    const DOOR_TAG: usize = 2;
    let mut encoding = try_to_bytes(&busy()).unwrap().into_vec();
    let bad_phase = with_byte(&encoding, PHASE_TAG, 7).expect("phase tag");
    assert_eq!(
        from_raw_bytes::<Lift>(&bad_phase),
        Err(DecodeError::UnknownVariant {
            type_name: "Phase",
            tag: 7
        })
    );
    let bad_door = with_byte(&encoding, DOOR_TAG, 2).expect("door tag");
    assert_eq!(
        from_raw_bytes::<Lift>(&bad_door),
        Err(DecodeError::UnknownVariant {
            type_name: "Doors",
            tag: 2,
        })
    );
    let (_, truncated) = encoding.split_last().unwrap();
    assert_eq!(
        from_raw_bytes::<Lift>(truncated),
        Err(DecodeError::UnexpectedEnd)
    );
    encoding.push(0);
    assert_eq!(
        from_raw_bytes::<Lift>(&encoding),
        Err(DecodeError::TrailingBytes(1))
    );
}

#[test]
fn a_skipped_field_is_refused_by_the_fallible_encoder() {
    #[derive(Serialize, Deserialize)]
    struct Skips {
        before: u16,
        #[serde(skip_serializing_if = "Option::is_none")]
        note: Option<u8>,
    }
    let skipped = Skips {
        before: 7,
        note: None,
    };
    assert_eq!(try_to_bytes(&skipped).ok(), None);
    assert_eq!(try_identity_bytes(&skipped).ok(), None);
    assert_eq!(try_to_bytes(&()).unwrap().as_slice(), []);
}

#[test]
fn a_table_by_enum_is_its_entries_in_variant_order() {
    use enum_map::{Enum, EnumMap};

    #[derive(Serialize, Deserialize, Enum, Clone, Copy, Debug, PartialEq, Eq)]
    enum Shaft {
        East,
        West,
    }
    #[derive(Serialize, Deserialize, Debug, Default, PartialEq, Eq)]
    struct Shafts(EnumMap<Shaft, u16>);
    let shafts = Shafts(EnumMap::from_array([0x0102, 0x0304]));
    let encoding = try_to_bytes(&shafts).unwrap();
    assert_eq!(encoding.as_slice(), [2, 1, 4, 3]);
    assert_eq!(
        from_bytes::<Shafts>(&encoding),
        Ok(Shafts(EnumMap::from_array([0x0102, 0x0304])))
    );
}

#[test]
fn a_constrained_integer_keeps_its_encoding_and_refuses_what_it_cant_hold() {
    use core::num::{NonZeroI16, NonZeroU8};
    #[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
    struct Constrained {
        small: NonZeroU8,
        signed: NonZeroI16,
    }

    let value = Constrained {
        small: NonZeroU8::new(7).unwrap(),
        signed: NonZeroI16::new(-3).unwrap(),
    };
    assert_eq!(try_to_bytes(&value).unwrap().as_slice(), [7, 0xfd, 0xff]);
    assert_eq!(from_bytes(&try_to_bytes(&value).unwrap()), Ok(value));
    assert_eq!(
        from_raw_bytes::<Constrained>(&[0, 0xfd, 0xff]),
        Err(DecodeError::Refused)
    );
}

#[test]
fn a_big_array_is_its_elements_with_no_length() {
    #[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
    struct Wide {
        #[serde(with = "serde_big_array::BigArray")]
        cells: [u8; 40],
    }
    let wide = Wide { cells: [5; 40] };
    assert_eq!(try_to_bytes(&wide).unwrap().as_slice(), [5; 40]);
    assert_eq!(from_raw_bytes(&[5; 40]), Ok(wide));
    assert_eq!(
        from_raw_bytes::<Wide>(&[5; 39]),
        Err(DecodeError::UnexpectedEnd)
    );
}
