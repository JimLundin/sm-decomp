use super::samus::key::Pose;
use super::samus::{FrameNumber, SpriteId, SpriteSheet};
use types::FiringDirection;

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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Headings<T> {
    pub up_facing_right: T,
    pub up_right: T,
    pub right: T,
    pub down_right: T,
    pub down_facing_right: T,
    pub down_facing_left: T,
    pub down_left: T,
    pub left: T,
    pub up_left: T,
    pub up_facing_left: T,
}

impl<T> Headings<T> {
    #[must_use]
    pub const fn get(&self, heading: FiringDirection) -> &T {
        match heading {
            FiringDirection::UpFacingRight => &self.up_facing_right,
            FiringDirection::UpRight => &self.up_right,
            FiringDirection::Right => &self.right,
            FiringDirection::DownRight => &self.down_right,
            FiringDirection::DownFacingRight => &self.down_facing_right,
            FiringDirection::DownFacingLeft => &self.down_facing_left,
            FiringDirection::DownLeft => &self.down_left,
            FiringDirection::Left => &self.left,
            FiringDirection::UpLeft => &self.up_left,
            FiringDirection::UpFacingLeft => &self.up_facing_left,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Damage(u16);

impl TryFrom<u16> for Damage {
    type Error = u16;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        if value <= 32767 {
            Ok(Self(value))
        } else {
            Err(value)
        }
    }
}

impl Damage {
    #[must_use]
    pub const fn points(self) -> u16 {
        self.0
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold(u16);

impl TryFrom<u16> for Hold {
    type Error = u16;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        if value <= 32767 {
            Ok(Self(value))
        } else {
            Err(value)
        }
    }
}

impl Hold {
    #[must_use]
    pub const fn updates(self) -> u16 {
        self.0
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radius {
    pub x: u8,
    pub y: u8,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrailAppearanceId(pub u16);

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub hold: Hold,
    pub picture: SpriteId,
    pub radius: Radius,
    pub trail_appearance: TrailAppearanceId,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipEnd {
    Remove,
    RepeatFrom(FrameNumber),
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub frames: Vec<Frame>,
    pub end: ClipEnd,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipId {
    Flight(FiringDirection),
    Impact,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offset {
    pub x: i16,
    pub y: i16,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuzzleAim {
    Forbidden,
    PreviousAim,
    Aimed(FiringDirection),
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Muzzle {
    pub pose: Pose,
    pub aim: MuzzleAim,
    pub lift: u8,
    pub stationary: Headings<Offset>,
    pub moving: Headings<Offset>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailOffsets {
    pub left: Offset,
    pub right: Offset,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailAppearance {
    PowerBeam(TrailOffsets),
    Inactive,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailPresentation {
    EndsImmediately,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PowerBeam {
    pub sheet: SpriteSheet,
    pub flight: Headings<Clip>,
    pub impact: Clip,
    pub damage: Damage,
    pub trails: Vec<TrailAppearance>,
    pub trail_presentation: TrailPresentation,
}

impl PowerBeam {
    #[must_use]
    pub const fn clip(&self, id: ClipId) -> &Clip {
        match id {
            ClipId::Flight(heading) => self.flight.get(heading),
            ClipId::Impact => &self.impact,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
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

#[cfg(test)]
mod tests;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExhaustFrame {
    pub hold: std::num::NonZeroU16,
    pub look: crate::spritemap::SpriteAttributes,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct IntroMissile {
    pub sheet: SpriteSheet,
    pub flight: Clip,
    pub impact: Clip,
    pub damage: Damage,
    pub exhaust_offset: Offset,
    pub exhaust: Vec<ExhaustFrame>,
}
