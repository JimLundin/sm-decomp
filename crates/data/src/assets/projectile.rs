use super::samus::{SpriteId, SpriteSheet};
use enum_map::EnumMap;
use player::pose::Pose;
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

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
pub struct TrailAppearanceId(pub u16);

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ClipId {
    Flight(FiringDirection),
    Impact,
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
    fn fits_sheet(&self, sheet: &SpriteSheet) -> bool {
        !self.frames.is_empty()
            && self.end.fits(self.frames.len())
            && self
                .frames
                .iter()
                .all(|frame| sheet.sprite(frame.picture).is_some())
    }
}

impl Content {
    pub fn validate(&self) -> Result<(), Invalid> {
        use super::samus::map::MAP;

        let power = &self.power;
        let flights = FLIGHT_HEADINGS.into_iter().map(ClipId::Flight);
        for id in flights.chain([ClipId::Impact]) {
            power.validate_clip(id)?;
        }
        if power.impact.end != ClipEnding::Remove {
            return Err(Invalid::ClipLayout(ClipId::Impact));
        }
        for (index, muzzle) in self.muzzles.iter().enumerate() {
            self.validate_muzzle(index, muzzle.pose)?;
        }
        if let Some(entry) = MAP.iter().find(|entry| self.muzzle(entry.key).is_none()) {
            return Err(Invalid::MissingMuzzle(entry.key));
        }
        Ok(())
    }

    fn validate_muzzle(&self, index: usize, pose: Pose) -> Result<(), Invalid> {
        if self
            .muzzles
            .iter()
            .take(index)
            .any(|previous| previous.pose == pose)
        {
            return Err(Invalid::RepeatedMuzzle(pose));
        }
        if !super::samus::map::MAP.iter().any(|entry| entry.key == pose) {
            return Err(Invalid::UnknownMuzzle(pose));
        }
        Ok(())
    }
}

impl PowerBeam {
    fn validate_clip(&self, id: ClipId) -> Result<(), Invalid> {
        let clip = self.clip(id);
        if clip.frames.is_empty() {
            return Err(Invalid::ClipLayout(id));
        }
        if !clip.fits_sheet(&self.sheet)
            || clip.frames.iter().any(|frame| {
                self.trails
                    .get(usize::from(frame.trail_appearance.0))
                    .is_none()
            })
        {
            return Err(Invalid::ClipLink(id));
        }
        Ok(())
    }
}

impl IntroMissile {
    pub(crate) fn fits(&self) -> bool {
        self.flight.fits_sheet(&self.sheet)
            && self.impact.fits_sheet(&self.sheet)
            && !self.exhaust.is_empty()
    }
}
