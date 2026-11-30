use data::pose::PoseId;
use serde::{Deserialize, Serialize};

pub mod animation;
pub mod spritemap;
pub mod tiles;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MovementType {
    #[default]
    Standing,
    Running,
    NormalJumping,
    SpinJumping,
    MorphBallOnGround,
    Crouching,
    Falling,
    Unused07,
    MorphBallFalling,
    Unused09,
    KnockbackOrCrystalFlashEnding,
    Unused0B,
    Unused0C,
    Unused0D,
    TurningAroundOnGround,
    CrouchingTransition,
    Moonwalking,
    SpringBallOnGround,
    SpringBallInAir,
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
    MovementType::MorphBallOnGround,
    MovementType::Crouching,
    MovementType::Falling,
    MovementType::Unused07,
    MovementType::MorphBallFalling,
    MovementType::Unused09,
    MovementType::KnockbackOrCrystalFlashEnding,
    MovementType::Unused0B,
    MovementType::Unused0C,
    MovementType::Unused0D,
    MovementType::TurningAroundOnGround,
    MovementType::CrouchingTransition,
    MovementType::Moonwalking,
    MovementType::SpringBallOnGround,
    MovementType::SpringBallInAir,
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
            MovementType::MorphBallOnGround => 0x04,
            MovementType::Crouching => 0x05,
            MovementType::Falling => 0x06,
            MovementType::Unused07 => 0x07,
            MovementType::MorphBallFalling => 0x08,
            MovementType::Unused09 => 0x09,
            MovementType::KnockbackOrCrystalFlashEnding => 0x0A,
            MovementType::Unused0B => 0x0B,
            MovementType::Unused0C => 0x0C,
            MovementType::Unused0D => 0x0D,
            MovementType::TurningAroundOnGround => 0x0E,
            MovementType::CrouchingTransition => 0x0F,
            MovementType::Moonwalking => 0x10,
            MovementType::SpringBallOnGround => 0x11,
            MovementType::SpringBallInAir => 0x12,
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

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PoseFacing {
    Forward,
    Left,
    #[default]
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

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShotDirection {
    UpFacingRight,
    UpRight,
    #[default]
    Right,
    DownRight,
    DownFacingRight,
    DownFacingLeft,
    DownLeft,
    Left,
    UpLeft,
    UpFacingLeft,
}

const SHOT_DIRECTIONS: [ShotDirection; 10] = [
    ShotDirection::UpFacingRight,
    ShotDirection::UpRight,
    ShotDirection::Right,
    ShotDirection::DownRight,
    ShotDirection::DownFacingRight,
    ShotDirection::DownFacingLeft,
    ShotDirection::DownLeft,
    ShotDirection::Left,
    ShotDirection::UpLeft,
    ShotDirection::UpFacingLeft,
];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shot {
    Fires(ShotDirection),
    Withheld(u8),
}

impl Default for Shot {
    fn default() -> Self {
        Self::Fires(ShotDirection::default())
    }
}

impl TryFrom<u8> for Shot {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, u8> {
        if value & 0xF0 != 0 {
            return Ok(Self::Withheld(value));
        }
        SHOT_DIRECTIONS
            .get(usize::from(value))
            .map(|&direction| Self::Fires(direction))
            .ok_or(value)
    }
}

impl From<Shot> for u8 {
    fn from(shot: Shot) -> Self {
        match shot {
            Shot::Fires(direction) => match direction {
                ShotDirection::UpFacingRight => 0,
                ShotDirection::UpRight => 1,
                ShotDirection::Right => 2,
                ShotDirection::DownRight => 3,
                ShotDirection::DownFacingRight => 4,
                ShotDirection::DownFacingLeft => 5,
                ShotDirection::DownLeft => 6,
                ShotDirection::Left => 7,
                ShotDirection::UpLeft => 8,
                ShotDirection::UpFacingLeft => 9,
            },
            Shot::Withheld(byte) => byte,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PoseDefinition {
    pub facing: PoseFacing,
    pub movement: MovementType,
    pub next: Option<PoseId>,
    pub shot: Shot,
    pub y_offset: i8,
    pub y_radius: u8,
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
        self.definitions.get(usize::from(pose.0))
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
