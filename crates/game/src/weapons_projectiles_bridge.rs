use crate::intent::SpriteDraw;
use data::assets::projectile as asset;
use data::assets::samus::{SpriteSheet, map};
use data::pose::PoseId;
use data::spritemap::Spritemap;
use enum_map::EnumMap;
use player::pose::FiringDirection;
use projectiles as beam;
use types::Pair;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Content,
    Muzzle,
    Picture,
    Trail,
    World,
    Applicability,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct PowerContent {
    assets: asset::Content,
    #[serde(skip)]
    model: beam::PowerBeam,
}
impl PartialEq for PowerContent {
    fn eq(&self, other: &Self) -> bool {
        self.assets == other.assets
    }
}
impl Eq for PowerContent {}

macro_rules! paired_headings {
    ($($direction:ident),+ $(,)?) => {
        #[must_use]
        pub const fn heading(value: FiringDirection) -> beam::Heading {
            match value {
                $(FiringDirection::$direction => beam::Heading::$direction),+
            }
        }

        #[must_use]
        pub const fn firing_direction(value: beam::Heading) -> FiringDirection {
            match value {
                $(beam::Heading::$direction => FiringDirection::$direction),+
            }
        }
    };
}

paired_headings!(
    Left,
    Right,
    DownLeft,
    DownRight,
    UpLeft,
    UpRight,
    DownFacingLeft,
    DownFacingRight,
    UpFacingLeft,
    UpFacingRight,
);

#[must_use]
pub fn clip_id(id: asset::ClipId) -> beam::ClipId {
    beam::ClipId(format!("{id:?}"))
}
#[must_use]
pub fn picture(id: u16) -> beam::PictureId {
    beam::PictureId(id.to_string())
}
#[must_use]
pub fn appearance(id: u16) -> beam::TrailAppearanceId {
    beam::TrailAppearanceId(id.to_string())
}

impl PowerContent {
    pub fn new(assets: asset::Content) -> Result<Self, Fault> {
        let source = &assets.power;
        let trail = |id| power_appearance(&source.trails, id);
        let clips = asset::FLIGHT_HEADINGS
            .into_iter()
            .map(asset::ClipId::Flight)
            .chain([asset::ClipId::Impact])
            .map(|kind| {
                let clip = projectile_clip(source.clip(kind), &source.sheet, trail)?;
                Ok((clip_id(kind), clip))
            })
            .collect::<Result<_, Fault>>()?;
        let model = beam::PowerBeam {
            damage: beam::Damage::new(source.damage.points()).ok_or(Fault::Content)?,
            flying_clips: EnumMap::from_fn(|h| clip_id(asset::ClipId::Flight(firing_direction(h)))),
            impact_clip: clip_id(asset::ClipId::Impact),
            clips,
        };
        Ok(Self { assets, model })
    }
    pub fn validate_state(&self, state: &beam::State) -> Result<(), Fault> {
        if state
            .exhaust
            .iter()
            .any(|puff| !matches!(puff, beam::ExhaustSlot::Free))
        {
            return Err(Fault::Applicability);
        }
        let mut flying = false;
        for shot in state.slots.values() {
            flying |= self.validate_shot(shot)?;
        }
        if flying && state.count.0 == 0 {
            return Err(Fault::Applicability);
        }
        Ok(())
    }

    fn validate_shot(&self, shot: &beam::ShotState) -> Result<bool, Fault> {
        let (body, expected, flying) = match shot {
            beam::ShotState::Flying { body, .. } => {
                (body, &self.model.flying_clips[body.heading], true)
            }
            beam::ShotState::Impact { body } => (body, &self.model.impact_clip, false),
            beam::ShotState::Free { .. } => return Ok(false),
        };
        if body.kind != beam::ShotKind::Beam {
            return Err(Fault::Applicability);
        }
        if &body.clip != expected {
            return Err(Fault::Content);
        }
        let clip = self.model.clips.get(&body.clip).ok_or(Fault::Content)?;
        if body.next_frame.index() > clip.frames.len() {
            return Err(Fault::Content);
        }
        if let Some(picture) = &body.picture {
            sprite(&self.assets.power.sheet, picture)?;
        }
        if let Some(appearance) = &body.trail_appearance {
            self.trail(appearance)?;
        }
        Ok(flying)
    }

    fn trail(&self, id: &beam::TrailAppearanceId) -> Result<asset::TrailOffsets, Fault> {
        let index = id.0.parse::<usize>().map_err(|_| Fault::Trail)?;
        match self.assets.power.trails.get(index) {
            Some(asset::TrailAppearance::PowerBeam(offsets)) => Ok(*offsets),
            Some(asset::TrailAppearance::Inactive) | None => Err(Fault::Trail),
        }
    }

    pub(crate) fn flying_art(
        &self,
        pictures: &[beam::PictureIntent],
    ) -> Result<Vec<(&Spritemap, beam::ScreenCentre)>, Fault> {
        pictures
            .iter()
            .map(|intent| {
                Ok((
                    sprite(&self.assets.power.sheet, &intent.picture)?,
                    intent.screen,
                ))
            })
            .collect()
    }

    #[must_use]
    pub const fn model(&self) -> &beam::PowerBeam {
        &self.model
    }

    pub fn muzzle(&self, pose: PoseId) -> Result<beam::Muzzle, Fault> {
        let key = map::MAP
            .iter()
            .find(|entry| entry.id == pose)
            .ok_or(Fault::Muzzle)?
            .key;
        self.muzzle_for(key)
    }

    pub fn muzzle_for(&self, pose: player::pose::Pose) -> Result<beam::Muzzle, Fault> {
        let muzzle = self.assets.muzzle(pose).ok_or(Fault::Muzzle)?;
        let aim = match muzzle.aim {
            asset::MuzzleAim::Forbidden => beam::MuzzleAim::Forbidden,
            asset::MuzzleAim::PreviousAim => beam::MuzzleAim::PreviousAim,
            asset::MuzzleAim::Aimed(h) => beam::MuzzleAim::Aimed(heading(h)),
        };
        Ok(beam::Muzzle {
            aim,
            lift: u64::from(muzzle.lift),
            stationary: model_offsets(&muzzle.stationary),
            moving: model_offsets(&muzzle.moving),
        })
    }
}

pub(crate) fn projectile_clip(
    clip: &asset::Clip,
    sheet: &SpriteSheet,
    mut trail: impl FnMut(asset::TrailAppearanceId) -> Result<Option<beam::TrailAppearanceId>, Fault>,
) -> Result<beam::Clip, Fault> {
    if clip.frames.is_empty() {
        return Err(Fault::Content);
    }
    let frames = clip
        .frames
        .iter()
        .map(|frame| {
            sheet.sprite(frame.picture).ok_or(Fault::Picture)?;
            let trail_appearance = trail(frame.trail_appearance)?;
            Ok(beam::Frame {
                hold: beam::FrameHold::new(frame.hold.updates()).ok_or(Fault::Content)?,
                picture: picture(frame.picture.0),
                radius: Pair {
                    x: beam::Radius(frame.radius.x),
                    y: beam::Radius(frame.radius.y),
                },
                trail_appearance,
            })
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    let ending = match clip.end {
        asset::ClipEnd::Remove => beam::ClipEnding::Remove,
        asset::ClipEnd::RepeatFrom(at) => beam::ClipEnding::RepeatFrom(
            beam::ClipFrame::new(usize::from(at.0), frames.len()).ok_or(Fault::Content)?,
        ),
    };
    Ok(beam::Clip { frames, ending })
}

fn power_appearance(
    trails: &[asset::TrailAppearance],
    id: asset::TrailAppearanceId,
) -> Result<Option<beam::TrailAppearanceId>, Fault> {
    let trail = trails.get(usize::from(id.0)).ok_or(Fault::Trail)?;
    Ok(match trail {
        asset::TrailAppearance::PowerBeam(_) => Some(appearance(id.0)),
        asset::TrailAppearance::Inactive => None,
    })
}

pub(crate) fn draw_pictures(
    sheet: &SpriteSheet,
    pictures: &[beam::PictureIntent],
) -> Result<SpriteDraw, Fault> {
    let mut draw = SpriteDraw::default();
    for intent in pictures {
        draw.place(sprite(sheet, &intent.picture)?, screen_point(intent.screen));
    }
    Ok(draw)
}

fn sprite<'a>(sheet: &'a SpriteSheet, id: &beam::PictureId) -> Result<&'a Spritemap, Fault> {
    sheet.sprites.get(picture_index(id)?).ok_or(Fault::Picture)
}

pub(crate) fn picture_index(id: &beam::PictureId) -> Result<usize, Fault> {
    id.0.parse().map_err(|_| Fault::Picture)
}

pub(crate) fn screen_point(screen: beam::ScreenCentre) -> Pair<i32> {
    Pair {
        x: i32::from(screen.0.x.cast_signed()),
        y: i32::from(screen.0.y.cast_signed()),
    }
}

fn model_offsets(values: &asset::Headings<asset::Offset>) -> EnumMap<beam::Heading, beam::Offset> {
    EnumMap::from_fn(|heading| {
        let offset = values.get(firing_direction(heading));
        beam::Offset {
            x: i64::from(offset.x),
            y: i64::from(offset.y),
        }
    })
}
