use super::samus::key::Pose;
use super::samus::{FrameNumber, SpriteId, SpriteSheet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Heading {
    UpFacingRight,
    UpRight,
    Right,
    DownRight,
    DownFacingRight,
    DownFacingLeft,
    DownLeft,
    Left,
    UpLeft,
    UpFacingLeft,
}

impl Heading {
    pub const ALL: [Self; 10] = [
        Self::UpFacingRight,
        Self::UpRight,
        Self::Right,
        Self::DownRight,
        Self::DownFacingRight,
        Self::DownFacingLeft,
        Self::DownLeft,
        Self::Left,
        Self::UpLeft,
        Self::UpFacingLeft,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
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
    pub const fn get(&self, heading: Heading) -> &T {
        match heading {
            Heading::UpFacingRight => &self.up_facing_right,
            Heading::UpRight => &self.up_right,
            Heading::Right => &self.right,
            Heading::DownRight => &self.down_right,
            Heading::DownFacingRight => &self.down_facing_right,
            Heading::DownFacingLeft => &self.down_facing_left,
            Heading::DownLeft => &self.down_left,
            Heading::Left => &self.left,
            Heading::UpLeft => &self.up_left,
            Heading::UpFacingLeft => &self.up_facing_left,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radius {
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrailAppearanceId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub hold: Hold,
    pub picture: SpriteId,
    pub radius: Radius,
    pub trail_appearance: TrailAppearanceId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipEnd {
    Remove,
    RepeatFrom(FrameNumber),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub frames: Vec<Frame>,
    pub end: ClipEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipId {
    Flight(Heading),
    Impact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offset {
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuzzleAim {
    Forbidden,
    PreviousAim,
    Aimed(Heading),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Muzzle {
    pub pose: Pose,
    pub aim: MuzzleAim,
    pub lift: u8,
    pub stationary: Headings<Offset>,
    pub moving: Headings<Offset>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailOffsets {
    pub left: Offset,
    pub right: Offset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailAppearance {
    PowerBeam(TrailOffsets),
    Inactive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrailPresentation {
    EndsImmediately,
}

#[derive(Clone, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExhaustFrame {
    pub hold: std::num::NonZeroU16,
    pub look: crate::spritemap::SpriteAttributes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroMissile {
    pub sheet: SpriteSheet,
    pub flight: Clip,
    pub impact: Clip,
    pub damage: Damage,
    pub exhaust_offset: Offset,
    pub exhaust: Vec<ExhaustFrame>,
}
