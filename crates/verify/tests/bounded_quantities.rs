use std::fmt::Debug;
use std::mem::size_of;

use actors::shaft::overlay::{BurstWait, RumbleTurns};
use canonical::{DecodeError, from_raw_bytes, try_to_bytes};
use player::health::ProtectionFrames;
use render::light::{FadeCount, Level};
use scenes::options::BlockSize;
use serde::{Serialize, de::DeserializeOwned};
use types::PushFrames;
use types::program::{Frames, Times};
use types::room_cell::{DoorPlace, ShapeNumber};

fn assert_bytes<T: Debug + PartialEq + Serialize + DeserializeOwned>(value: T, bytes: &[u8]) {
    let encoded = try_to_bytes(&value);
    assert_eq!(
        encoded
            .as_ref()
            .map(canonical::CheckpointBytes::as_slice)
            .map_err(ToString::to_string),
        Ok(bytes),
        "{value:?}"
    );
    assert_eq!(from_raw_bytes::<T>(bytes), Ok(value));
}

#[test]
fn program_counts_and_door_wait_use_positive_words() {
    for (value, bytes) in [(1, [1, 0]), (0x0123, [0x23, 1]), (u16::MAX, [255, 255])] {
        assert_bytes(Frames::new(value).unwrap(), &bytes);
        assert_bytes(Times::new(value).unwrap(), &bytes);
    }
    assert_eq!(from_raw_bytes::<Frames>(&[0, 0]), Err(DecodeError::Refused));
    assert_eq!(from_raw_bytes::<Times>(&[0, 0]), Err(DecodeError::Refused));
}

#[test]
fn program_repeat_cursor_keeps_its_option_niche() {
    assert_eq!(size_of::<Option<Times>>(), size_of::<u16>());
}

#[test]
fn screen_brightness_and_dissolve_sizes_use_bytes() {
    assert_bytes(Level::BLACK, &[0]);
    assert_bytes(Level::FULL, &[15]);
    assert_bytes(BlockSize::SMALLEST, &[0]);
    assert_bytes(BlockSize::LARGEST, &[15]);

    assert_eq!(from_raw_bytes::<Level>(&[16]), Err(DecodeError::Refused));
    assert_eq!(
        from_raw_bytes::<BlockSize>(&[16]),
        Err(DecodeError::Refused)
    );
}

#[test]
fn fade_count_and_protection_frames_use_a_word_and_a_byte() {
    assert_bytes(FadeCount::ZERO, &[0, 0]);
    assert_bytes(FadeCount::new(32_768).unwrap(), &[0, 128]);
    assert_bytes(ProtectionFrames::ZERO, &[0]);
    assert_bytes(ProtectionFrames::HIT_GRANT, &[96]);

    assert_eq!(
        from_raw_bytes::<FadeCount>(&[1, 128]),
        Err(DecodeError::Refused)
    );
    assert_eq!(
        from_raw_bytes::<ProtectionFrames>(&[97]),
        Err(DecodeError::Refused)
    );
}

#[test]
fn authored_door_places_round_trip_through_current_checkpoints() {
    for number in [0u16, 127, 128, u16::MAX] {
        assert_bytes(DoorPlace(number), &number.to_le_bytes());
    }
}

#[test]
fn authored_shape_numbers_can_address_the_expanded_catalog() {
    for number in [0u16, 31, 32, u16::MAX] {
        assert_bytes(ShapeNumber(number), &number.to_le_bytes());
    }
}

#[test]
fn push_frames_and_shaft_rumble_counts_use_a_byte() {
    assert_bytes(PushFrames::NONE, &[0]);
    assert_bytes(PushFrames::new(45).unwrap(), &[45]);
    assert_bytes(RumbleTurns::ZERO, &[0]);
    assert_bytes(RumbleTurns::MAX, &[48]);
    assert_bytes(BurstWait::ZERO, &[0]);
    assert_bytes(BurstWait::MAX, &[4]);

    assert_eq!(
        from_raw_bytes::<PushFrames>(&[46]),
        Err(DecodeError::Refused)
    );
    assert_eq!(
        from_raw_bytes::<RumbleTurns>(&[49]),
        Err(DecodeError::Refused)
    );
    assert_eq!(from_raw_bytes::<BurstWait>(&[5]), Err(DecodeError::Refused));
}
