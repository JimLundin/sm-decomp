use super::{
    DEFINITION_BYTES, MovementType, POSE_COUNT, PoseDefinition, PoseId, Why, decode_poses,
};
use crate::samus::rom_tables::records::{PoseFacing, Poses, Shot};
use types::weapons::FiringDirection;

#[test]
fn every_movement_type_round_trips_and_1c_is_an_error() {
    for value in 0..0x1C_u8 {
        assert_eq!(MovementType::from_number(value).map(u8::from), Ok(value));
    }
    assert_eq!(MovementType::from_number(0x1C), Err(0x1C));
}

#[test]
fn every_shot_byte_round_trips_and_a_to_f_are_errors() {
    for value in (0..10_u8).chain(0x10..=0xFF) {
        assert_eq!(Shot::from_number(value).map(u8::from), Ok(value));
    }
    for value in 10..0x10_u8 {
        assert_eq!(Shot::from_number(value), Err(value));
    }
    assert_eq!(Shot::from_number(0xFA), Ok(Shot::Withheld(0xFA)));
}

struct DirectionCase {
    source_byte: u8,
    direction: FiringDirection,
    canonical_tag: u8,
}

const SHOT_DIRECTIONS: [DirectionCase; 10] = [
    DirectionCase {
        source_byte: 0,
        direction: FiringDirection::UpFacingRight,
        canonical_tag: 9,
    },
    DirectionCase {
        source_byte: 1,
        direction: FiringDirection::UpRight,
        canonical_tag: 5,
    },
    DirectionCase {
        source_byte: 2,
        direction: FiringDirection::Right,
        canonical_tag: 1,
    },
    DirectionCase {
        source_byte: 3,
        direction: FiringDirection::DownRight,
        canonical_tag: 3,
    },
    DirectionCase {
        source_byte: 4,
        direction: FiringDirection::DownFacingRight,
        canonical_tag: 7,
    },
    DirectionCase {
        source_byte: 5,
        direction: FiringDirection::DownFacingLeft,
        canonical_tag: 6,
    },
    DirectionCase {
        source_byte: 6,
        direction: FiringDirection::DownLeft,
        canonical_tag: 2,
    },
    DirectionCase {
        source_byte: 7,
        direction: FiringDirection::Left,
        canonical_tag: 0,
    },
    DirectionCase {
        source_byte: 8,
        direction: FiringDirection::UpLeft,
        canonical_tag: 4,
    },
    DirectionCase {
        source_byte: 9,
        direction: FiringDirection::UpFacingLeft,
        canonical_tag: 8,
    },
];

#[test]
fn pose_shot_bytes_decode_to_shared_checkpoint_directions() {
    for DirectionCase {
        source_byte: byte,
        direction,
        canonical_tag: tag,
    } in SHOT_DIRECTIONS
    {
        let poses = decode_poses(&[[0, 0, 0xFF, byte, 0, 0, 0, 0]]).unwrap();
        let shot = poses.get(PoseId(0)).unwrap().shot;
        assert_eq!(shot, Shot::Fires(direction));
        assert_eq!(u8::from(shot), byte);
        assert_eq!(
            canonical::try_to_bytes(&direction).unwrap().as_slice(),
            [tag]
        );
        assert_eq!(canonical::from_raw_bytes(&[tag]), Ok(direction));
    }
}

#[test]
fn every_facing_byte_round_trips() {
    for value in 0..=0xFF_u8 {
        assert_eq!(u8::from(PoseFacing::from(value)), value);
    }
    assert_eq!(PoseFacing::from(2), PoseFacing::Unknown(2));
}

#[test]
fn an_entry_decodes_field_by_field() {
    let poses = decode_poses(&[
        [0x04, 0x00, 0xFF, 0x07, 0x06, 0x00, 0x15, 0x00],
        [0x08, 0x0F, 0x01, 0xFA, 0xFC, 0x00, 0x15, 0x00],
    ])
    .unwrap();
    assert_eq!(poses.len(), 2);
    assert_eq!(poses.get(PoseId(0)), Some(&STANDING_FACING_LEFT));
    assert_eq!(
        poses.get(PoseId(1)),
        Some(&PoseDefinition {
            facing: PoseFacing::Right,
            movement: MovementType::CrouchingTransition,
            next: Some(PoseId(1)),
            shot: Shot::Withheld(0xFA),
            y_offset: -4,
            y_radius: 0x15,
        })
    );
    assert_eq!(poses.get(PoseId(2)), None);
}

#[test]
fn a_bad_movement_type_or_shot_names_its_pose() {
    const BLANK: [u8; DEFINITION_BYTES] = [0; DEFINITION_BYTES];
    let bad_movement = [BLANK, definition_with(1, 0x1C)];
    assert_eq!(
        decode_poses(&bad_movement),
        Err(crate::samus::pose_fault(
            PoseId(1),
            "movement type",
            Why::Unknown
        ))
    );
    let bad_shot = [definition_with(3, 0x0A), BLANK];
    assert_eq!(
        decode_poses(&bad_shot),
        Err(crate::samus::pose_fault(
            PoseId(0),
            "shot direction",
            Why::Unknown
        ))
    );
}

fn definition_with(offset: usize, byte: u8) -> [u8; DEFINITION_BYTES] {
    crate::rom::patched_image(
        &[0; DEFINITION_BYTES],
        &[crate::rom::TestPatch::bytes(offset, &[byte])],
    )
    .try_into()
    .unwrap()
}

const STANDING_FACING_LEFT: PoseDefinition = PoseDefinition {
    facing: PoseFacing::Left,
    movement: MovementType::Standing,
    next: None,
    shot: Shot::Fires(FiringDirection::Left),
    y_offset: 6,
    y_radius: 0x15,
};

const STANDING_FACING_FORWARD: PoseDefinition = PoseDefinition {
    facing: PoseFacing::Forward,
    movement: MovementType::Standing,
    next: None,
    shot: Shot::Withheld(0xFF),
    y_offset: 8,
    y_radius: 0x18,
};

const UP_RIGHT_AIM: PoseDefinition = PoseDefinition {
    facing: PoseFacing::Right,
    movement: MovementType::Standing,
    next: Some(PoseId(1)),
    shot: Shot::Fires(FiringDirection::UpFacingRight),
    y_offset: 6,
    y_radius: 0x15,
};

const DOWN_LEFT_CROUCH: PoseDefinition = PoseDefinition {
    facing: PoseFacing::Left,
    movement: MovementType::CrouchingTransition,
    next: None,
    shot: Shot::Fires(FiringDirection::DownLeft),
    y_offset: 3,
    y_radius: 0x15,
};

fn is_forward(poses: &Poses, number: u16) -> bool {
    poses.get(PoseId(number)).map(|pose| pose.facing) == Some(PoseFacing::Forward)
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_pose_table_decodes_as_the_bank_log_says() {
    let cartridge = crate::rom::required_rom();
    let poses = crate::samus::rom_tables::poses(cartridge.lorom()).unwrap();
    assert_eq!(poses.len(), usize::from(POSE_COUNT));
    assert_eq!(poses.get(PoseId(0)), Some(&STANDING_FACING_FORWARD));
    assert_eq!(poses.get(PoseId(3)), Some(&UP_RIGHT_AIM));
    assert_eq!(
        poses.get(PoseId(0x22)).map(|pose| pose.facing),
        Some(PoseFacing::Unknown(2))
    );
    assert_eq!(poses.get(PoseId(0xFC)), Some(&DOWN_LEFT_CROUCH));
    let forward = (0..0xFD_u16)
        .filter(|&number| is_forward(&poses, number))
        .collect::<Vec<u16>>();
    assert_eq!(forward, [0, 0x9B]);
}
