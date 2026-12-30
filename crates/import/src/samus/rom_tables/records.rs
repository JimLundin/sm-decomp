use data::assets::projectile::FLIGHT_HEADINGS;
use data::pose::PoseId;
use serde::{Deserialize, Serialize};
use types::weapons::FiringDirection;

pub mod animation;
pub mod spritemap;
pub mod tiles;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MovementType {
    Standing,
    Running,
    NormalJumping,
    SpinJumping,
    MorphBallRolling,
    Crouching,
    Falling,
    Unused07,
    MorphBallFalling,
    Unused09,
    Recoiling,
    Unused0B,
    Unused0C,
    Unused0D,
    GroundTurning,
    CrouchingTransition,
    Moonwalking,
    SpringBallRolling,
    SpringBallAirborne,
    SpringBallFalling,
    WallJumping,
    RanIntoWall,
    Grappling,
    TurningAroundJumping,
    TurningAroundFalling,
    DamageBoost,
    GrabbedByDraygon,
    Shinespark,
}

const MOVEMENT_TYPES: [MovementType; 0x1C] = [
    MovementType::Standing,
    MovementType::Running,
    MovementType::NormalJumping,
    MovementType::SpinJumping,
    MovementType::MorphBallRolling,
    MovementType::Crouching,
    MovementType::Falling,
    MovementType::Unused07,
    MovementType::MorphBallFalling,
    MovementType::Unused09,
    MovementType::Recoiling,
    MovementType::Unused0B,
    MovementType::Unused0C,
    MovementType::Unused0D,
    MovementType::GroundTurning,
    MovementType::CrouchingTransition,
    MovementType::Moonwalking,
    MovementType::SpringBallRolling,
    MovementType::SpringBallAirborne,
    MovementType::SpringBallFalling,
    MovementType::WallJumping,
    MovementType::RanIntoWall,
    MovementType::Grappling,
    MovementType::TurningAroundJumping,
    MovementType::TurningAroundFalling,
    MovementType::DamageBoost,
    MovementType::GrabbedByDraygon,
    MovementType::Shinespark,
];

impl TryFrom<u8> for MovementType {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, u8> {
        MOVEMENT_TYPES.get(usize::from(value)).copied().ok_or(value)
    }
}

impl From<MovementType> for u8 {
    fn from(movement: MovementType) -> Self {
        match movement {
            MovementType::Standing => 0x00,
            MovementType::Running => 0x01,
            MovementType::NormalJumping => 0x02,
            MovementType::SpinJumping => 0x03,
            MovementType::MorphBallRolling => 0x04,
            MovementType::Crouching => 0x05,
            MovementType::Falling => 0x06,
            MovementType::Unused07 => 0x07,
            MovementType::MorphBallFalling => 0x08,
            MovementType::Unused09 => 0x09,
            MovementType::Recoiling => 0x0A,
            MovementType::Unused0B => 0x0B,
            MovementType::Unused0C => 0x0C,
            MovementType::Unused0D => 0x0D,
            MovementType::GroundTurning => 0x0E,
            MovementType::CrouchingTransition => 0x0F,
            MovementType::Moonwalking => 0x10,
            MovementType::SpringBallRolling => 0x11,
            MovementType::SpringBallAirborne => 0x12,
            MovementType::SpringBallFalling => 0x13,
            MovementType::WallJumping => 0x14,
            MovementType::RanIntoWall => 0x15,
            MovementType::Grappling => 0x16,
            MovementType::TurningAroundJumping => 0x17,
            MovementType::TurningAroundFalling => 0x18,
            MovementType::DamageBoost => 0x19,
            MovementType::GrabbedByDraygon => 0x1A,
            MovementType::Shinespark => 0x1B,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PoseFacing {
    Forward,
    Left,
    Right,
    Unknown(u8),
}

impl From<u8> for PoseFacing {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Forward,
            4 => Self::Left,
            8 => Self::Right,
            other => Self::Unknown(other),
        }
    }
}

impl From<PoseFacing> for u8 {
    fn from(facing: PoseFacing) -> Self {
        match facing {
            PoseFacing::Forward => 0,
            PoseFacing::Left => 4,
            PoseFacing::Right => 8,
            PoseFacing::Unknown(other) => other,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shot {
    Fires(FiringDirection),
    Withheld(u8),
}

impl Default for Shot {
    fn default() -> Self {
        Self::Fires(FiringDirection::Right)
    }
}

impl TryFrom<u8> for Shot {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, u8> {
        if value & 0xF0 != 0 {
            Ok(Self::Withheld(value))
        } else {
            FLIGHT_HEADINGS
                .get(usize::from(value))
                .map(|&direction| Self::Fires(direction))
                .ok_or(value)
        }
    }
}

impl From<Shot> for u8 {
    fn from(shot: Shot) -> Self {
        match shot {
            Shot::Fires(direction) => match direction {
                FiringDirection::UpFacingRight => 0,
                FiringDirection::UpRight => 1,
                FiringDirection::Right => 2,
                FiringDirection::DownRight => 3,
                FiringDirection::DownFacingRight => 4,
                FiringDirection::DownFacingLeft => 5,
                FiringDirection::DownLeft => 6,
                FiringDirection::Left => 7,
                FiringDirection::UpLeft => 8,
                FiringDirection::UpFacingLeft => 9,
            },
            Shot::Withheld(byte) => byte,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PoseDefinition {
    pub facing: PoseFacing,
    pub movement: MovementType,
    pub next: Option<PoseId>,
    pub shot: Shot,
    pub y_offset: i8,
    pub y_radius: u8,
}

impl Default for PoseDefinition {
    fn default() -> Self {
        Self {
            facing: PoseFacing::Right,
            movement: MovementType::Standing,
            next: None,
            shot: Shot::default(),
            y_offset: 0,
            y_radius: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Poses {
    definitions: Vec<PoseDefinition>,
}

impl Poses {
    #[must_use]
    pub const fn new(definitions: Vec<PoseDefinition>) -> Self {
        Self { definitions }
    }

    #[must_use]
    pub fn get(&self, pose: PoseId) -> Option<&PoseDefinition> {
        self.definitions.get(pose.index())
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.definitions.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }
}
