use super::samus::{SpriteId, SpriteSheet};
use enum_map::EnumMap;
use player::pose::Pose;
use projectiles::{ClipEnding, Damage, FrameHold, MuzzleAim};
pub use projectiles::{PowerClipId as ClipId, PowerTrailId as TrailAppearanceId};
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

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Frame {
    pub hold: FrameHold,
    pub picture: SpriteId,
    pub radius: types::Pair<projectiles::Radius>,
    pub trail_appearance: TrailAppearanceId,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Clip {
    pub frames: Vec<Frame>,
    pub end: ClipEnding,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Offset {
    pub x: i16,
    pub y: i16,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Muzzle {
    pub pose: Pose,
    pub aim: MuzzleAim,
    pub lift: u8,
    pub stationary: EnumMap<FiringDirection, Offset>,
    pub moving: EnumMap<FiringDirection, Offset>,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct TrailOffsets {
    pub left: Offset,
    pub right: Offset,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum TrailAppearance {
    PowerBeam(TrailOffsets),
    Inactive,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum TrailPresentation {
    EndsImmediately,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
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

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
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

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct ExhaustFrame {
    pub hold: std::num::NonZeroU16,
    pub look: crate::spritemap::SpriteAttributes,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct IntroMissile {
    pub sheet: SpriteSheet,
    pub flight: Clip,
    pub impact: Clip,
    pub damage: Damage,
    pub exhaust_offset: Offset,
    pub exhaust: Vec<ExhaustFrame>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalid {
    ClipLayout(ClipId),
    ClipLink(ClipId),
    RepeatedMuzzle(Pose),
    UnknownMuzzle(Pose),
    MissingMuzzle(Pose),
}

impl Clip {
    fn is_sheet_compatible(&self, sheet: &SpriteSheet) -> bool {
        !self.frames.is_empty()
            && self.end.can_fit(self.frames.len())
            && self
                .frames
                .iter()
                .all(|frame| sheet.sprite(frame.picture).is_some())
    }
}

impl Content {
    pub fn validate(&self) -> Result<(), Invalid> {
        let power = &self.power;
        let flights = FLIGHT_HEADINGS.into_iter().map(ClipId::Flight);
        for id in flights.chain([ClipId::Impact]) {
            power.validate_clip(id)?;
        }
        if power.impact.end == ClipEnding::Remove {
            self.validate_muzzles()
        } else {
            Err(Invalid::ClipLayout(ClipId::Impact))
        }
    }

    fn validate_muzzles(&self) -> Result<(), Invalid> {
        use super::samus::map::MAP;

        for (index, muzzle) in self.muzzles.iter().enumerate() {
            self.validate_muzzle(index, muzzle.pose)?;
        }
        match MAP.iter().find(|entry| self.muzzle(entry.key).is_none()) {
            Some(entry) => Err(Invalid::MissingMuzzle(entry.key)),
            None => Ok(()),
        }
    }

    fn validate_muzzle(&self, index: usize, pose: Pose) -> Result<(), Invalid> {
        if self
            .muzzles
            .iter()
            .take(index)
            .any(|previous| previous.pose == pose)
        {
            Err(Invalid::RepeatedMuzzle(pose))
        } else {
            check_known_muzzle(pose)
        }
    }
}

fn check_known_muzzle(pose: Pose) -> Result<(), Invalid> {
    if super::samus::map::MAP.iter().any(|entry| entry.key == pose) {
        Ok(())
    } else {
        Err(Invalid::UnknownMuzzle(pose))
    }
}

impl PowerBeam {
    fn validate_clip(&self, id: ClipId) -> Result<(), Invalid> {
        let clip = self.clip(id);
        if clip.frames.is_empty() {
            Err(Invalid::ClipLayout(id))
        } else {
            self.validate_clip_links(id, clip)
        }
    }

    fn validate_clip_links(&self, id: ClipId, clip: &Clip) -> Result<(), Invalid> {
        if !clip.is_sheet_compatible(&self.sheet)
            || clip.frames.iter().any(|frame| {
                self.trails
                    .get(usize::from(frame.trail_appearance.0))
                    .is_none()
            })
        {
            Err(Invalid::ClipLink(id))
        } else {
            Ok(())
        }
    }
}

impl IntroMissile {
    pub(crate) fn is_well_formed(&self) -> bool {
        self.flight.is_sheet_compatible(&self.sheet)
            && self.impact.is_sheet_compatible(&self.sheet)
            && !self.exhaust.is_empty()
    }
}
