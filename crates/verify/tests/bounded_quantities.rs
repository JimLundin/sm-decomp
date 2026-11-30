use std::fmt::Debug;
use std::mem::size_of;

use boss_ceres_ridley::Wait;
use canonical::{DecodeError, from_bytes, to_bytes};
use samus_health::ProtectionFrames;
use serde::{Serialize, de::DeserializeOwned};
use types::light::{FadeCount, Level};
use types::options::BlockSize;
use types::program::{Frames, Times};
use types::room_cell::{DoorPlace, ShapeNumber};

fn assert_bytes<T: Debug + PartialEq + Serialize + DeserializeOwned>(value: T, bytes: &[u8]) {
    assert_eq!(to_bytes(&value), bytes, "{value:?}");
    assert_eq!(from_bytes::<T>(bytes), Ok(value));
}

#[test]
fn program_counts_and_door_wait_use_positive_words() {
    for (value, bytes) in [(1, [1, 0]), (0x0123, [0x23, 1]), (u16::MAX, [255, 255])] {
        assert_bytes(Frames::new(value).unwrap(), &bytes);
        assert_bytes(Times::new(value).unwrap(), &bytes);
        assert_bytes(Wait::new(value).unwrap(), &bytes);
    }
    assert_eq!(from_bytes::<Frames>(&[0, 0]), Err(DecodeError::Refused));
    assert_eq!(from_bytes::<Times>(&[0, 0]), Err(DecodeError::Refused));
    assert_eq!(from_bytes::<Wait>(&[0, 0]), Err(DecodeError::Refused));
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

    assert_eq!(from_bytes::<Level>(&[16]), Err(DecodeError::Refused));
    assert_eq!(from_bytes::<BlockSize>(&[16]), Err(DecodeError::Refused));
}

#[test]
fn fade_count_and_protection_frames_use_a_word_and_a_byte() {
    assert_bytes(FadeCount::ZERO, &[0, 0]);
    assert_bytes(FadeCount::new(32_768).unwrap(), &[0, 128]);
    assert_bytes(ProtectionFrames::ZERO, &[0]);
    assert_bytes(ProtectionFrames::HIT_GRANT, &[96]);

    assert_eq!(
        from_bytes::<FadeCount>(&[1, 128]),
        Err(DecodeError::Refused)
    );
    assert_eq!(
        from_bytes::<ProtectionFrames>(&[97]),
        Err(DecodeError::Refused)
    );
}

#[test]
fn door_places_use_one_checked_byte() {
    for number in [0, 127] {
        assert_bytes(DoorPlace::new(number).unwrap(), &[number]);
    }
    assert_eq!(from_bytes::<DoorPlace>(&[128]), Err(DecodeError::Refused));
}

#[test]
fn slope_shape_numbers_use_one_checked_byte() {
    for number in [0, 31] {
        assert_bytes(ShapeNumber::new(number).unwrap(), &[number]);
    }
    assert_eq!(from_bytes::<ShapeNumber>(&[32]), Err(DecodeError::Refused));
}
