use super::samus::key::Pose;
use super::samus::{SpriteId, SpriteSheet};
use enum_map::EnumMap;
use projectiles::{ClipEnding, Damage, FrameHold, MuzzleAim};
use types::weapons::FiringDirection;

pub const FLIGHT_HEADINGS: [FiringDirection; 10] = [
    FiringDirection::UpFacingRight,
    FiringDirection::UpRight,
    FiringDirection::Right,
    FiringDirection::DownRight,
    FiringDirection::DownFacingRight,
    FiringDirection::DownFacingLeft,
    FiringDirection::DownLeft,
    FiringDirection::Left,
    FiringDirection::UpLeft,
    FiringDirection::UpFacingLeft,
];

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrailAppearanceId(pub u16);

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub hold: FrameHold,
    pub picture: SpriteId,
    pub radius: types::Pair<projectiles::Radius>,
    pub trail_appearance: TrailAppearanceId,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub frames: Vec<Frame>,
    pub end: ClipEnding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipId {
    Flight(FiringDirection),
    Impact,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offset {
    pub x: i16,
    pub y: i16,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Muzzle {
    pub pose: Pose,
    pub aim: MuzzleAim,
    pub lift: u8,
    pub stationary: EnumMap<FiringDirection, Offset>,
    pub moving: EnumMap<FiringDirection, Offset>,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailOffsets {
    pub left: Offset,
    pub right: Offset,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailAppearance {
    PowerBeam(TrailOffsets),
    Inactive,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailPresentation {
    EndsImmediately,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct PowerBeam {
    pub sheet: SpriteSheet,
    pub flight: EnumMap<FiringDirection, Clip>,
    pub impact: Clip,
    pub damage: Damage,
    pub trails: Vec<TrailAppearance>,
    pub trail_presentation: TrailPresentation,
}

impl PowerBeam {
    #[must_use]
    pub fn clip(&self, id: ClipId) -> &Clip {
        match id {
            ClipId::Flight(heading) => &self.flight[heading],
            ClipId::Impact => &self.impact,
        }
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub power: PowerBeam,
    pub muzzles: Vec<Muzzle>,
}

impl Content {
    #[must_use]
    pub fn muzzle(&self, pose: Pose) -> Option<&Muzzle> {
        self.muzzles.iter().find(|muzzle| muzzle.pose == pose)
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExhaustFrame {
    pub hold: std::num::NonZeroU16,
    pub look: crate::spritemap::SpriteAttributes,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct IntroMissile {
    pub sheet: SpriteSheet,
    pub flight: Clip,
    pub impact: Clip,
    pub damage: Damage,
    pub exhaust_offset: Offset,
    pub exhaust: Vec<ExhaustFrame>,
}
