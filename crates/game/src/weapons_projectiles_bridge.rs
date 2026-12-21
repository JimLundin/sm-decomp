use crate::intent::SpriteDraw;
use data::assets::projectile as asset;
use data::assets::samus::{SpriteSheet, map};
use data::pose::PoseId;
use data::spritemap::Spritemap;
use enum_map::EnumMap;
use projectiles as beam;
use types::Pair;
use types::weapons::FiringDirection;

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
    #[serde(skip)]
    largest_radius: Pair<beam::Radius>,
}
impl PartialEq for PowerContent {
    fn eq(&self, other: &Self) -> bool {
        self.assets == other.assets
    }
}
impl Eq for PowerContent {}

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
            damage: source.damage,
            flying_clips: EnumMap::from_fn(|h| clip_id(asset::ClipId::Flight(h))),
            impact_clip: clip_id(asset::ClipId::Impact),
            clips,
        };
        let largest_radius = model.clips.values().flat_map(|clip| &clip.frames).fold(
            Pair {
                x: beam::Radius(0),
                y: beam::Radius(0),
            },
            |largest, frame| Pair {
                x: beam::Radius(largest.x.0.max(frame.radius.x.0)),
                y: beam::Radius(largest.y.0.max(frame.radius.y.0)),
            },
        );
        Ok(Self {
            assets,
            model,
            largest_radius,
        })
    }

    pub(crate) const fn largest_radius(&self) -> Pair<beam::Radius> {
        self.largest_radius
    }
    pub fn validate_state(&self, state: &beam::State) -> Result<(), Fault> {
        if state
            .exhaust
            .iter()
            .any(|puff| !matches!(puff, beam::ExhaustSlot::Free))
        {
            return Err(Fault::Applicability);
        }
        for shot in state.slots.values() {
            self.validate_shot(shot)?;
        }
        let flying = state
            .slots
            .values()
            .find(|shot| matches!(shot, beam::ShotState::Flying { .. }));
        if let (beam::ShotCount(0), Some(_)) = (state.count, flying) {
            return Err(Fault::Applicability);
        }
        Ok(())
    }

    fn validate_shot(&self, shot: &beam::ShotState) -> Result<(), Fault> {
        let (body, expected) = match shot {
            beam::ShotState::Flying { body, .. } => (body, &self.model.flying_clips[body.heading]),
            beam::ShotState::Impact { body } => (body, &self.model.impact_clip),
            beam::ShotState::Free { .. } => return Ok(()),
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
        Ok(())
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
        Ok(beam::Muzzle {
            aim: muzzle.aim,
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
                hold: frame.hold,
                picture: picture(frame.picture.0),
                radius: frame.radius,
                trail_appearance,
            })
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    if !clip.end.fits(frames.len()) {
        return Err(Fault::Content);
    }
    Ok(beam::Clip {
        frames,
        ending: clip.end,
    })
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

fn model_offsets(
    values: &EnumMap<FiringDirection, asset::Offset>,
) -> EnumMap<FiringDirection, beam::Offset> {
    EnumMap::from_fn(|heading| {
        let offset = values[heading];
        beam::Offset {
            x: i64::from(offset.x),
            y: i64::from(offset.y),
        }
    })
}
