use crate::intent::SpriteDraw;
use data::assets::projectile as asset;
use data::assets::samus::{SpriteId, SpriteSheet, map};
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
                Ok((beam::ClipId::PowerBeam(kind), clip))
            })
            .collect::<Result<_, Fault>>()?;
        let model = beam::PowerBeam {
            damage: source.damage,
            flying_clips: EnumMap::from_fn(|h| beam::ClipId::PowerBeam(asset::ClipId::Flight(h))),
            impact_clip: beam::ClipId::PowerBeam(asset::ClipId::Impact),
            clips,
        };
        let largest_radius = model.clips.values().flat_map(|clip| &clip.frames).fold(
            Pair {
                x: beam::Radius(0),
                y: beam::Radius(0),
            },
            |largest, frame| largest_radii(largest, frame.radius),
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
        match shot {
            beam::ShotState::Flying { body, .. } => {
                self.validate_shot_body(body, self.model.flying_clips[body.heading])
            }
            beam::ShotState::Impact { body } => {
                self.validate_shot_body(body, self.model.impact_clip)
            }
            beam::ShotState::Free { .. } => Ok(()),
        }
    }

    fn validate_shot_body(
        &self,
        body: &beam::ShotBody,
        expected: beam::ClipId,
    ) -> Result<(), Fault> {
        if body.kind != beam::ShotKind::Beam {
            return Err(Fault::Applicability);
        }
        if body.clip != expected {
            return Err(Fault::Content);
        }
        let clip = self.model.clips.get(&body.clip).ok_or(Fault::Content)?;
        if body.next_frame.index() > clip.frames.len() {
            return Err(Fault::Content);
        }
        if let Some(picture) = body.picture {
            let _ = sprite(&self.assets.power.sheet, picture)?;
        }
        if let Some(appearance) = body.trail_appearance {
            let _ = self.trail(appearance)?;
        }
        Ok(())
    }

    fn trail(&self, id: beam::TrailAppearanceId) -> Result<asset::TrailOffsets, Fault> {
        let beam::TrailAppearanceId::PowerBeam(beam::PowerTrailId(index)) = id else {
            return Err(Fault::Trail);
        };
        match self.assets.power.trails.get(usize::from(index)) {
            Some(&asset::TrailAppearance::PowerBeam(offsets)) => Ok(offsets),
            Some(asset::TrailAppearance::Inactive) | None => Err(Fault::Trail),
        }
    }

    pub(crate) fn flying_art(
        &self,
        pictures: &[beam::PictureIntent],
    ) -> Result<Vec<PlacedSprite<'_>>, Fault> {
        pictures
            .iter()
            .map(|intent| PlacedSprite::bind(&self.assets.power.sheet, intent))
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
            let SpriteId(picture) = frame.picture;
            let _ = sheet.sprite(frame.picture).ok_or(Fault::Picture)?;
            let trail_appearance = trail(frame.trail_appearance)?;
            Ok(beam::Frame {
                hold: frame.hold,
                picture: beam::PictureId(picture),
                radius: frame.radius,
                trail_appearance,
            })
        })
        .collect::<Result<Vec<_>, Fault>>()?;
    if clip.end.fits(frames.len()) {
        Ok(beam::Clip {
            frames,
            ending: clip.end,
        })
    } else {
        Err(Fault::Content)
    }
}

fn power_appearance(
    trails: &[asset::TrailAppearance],
    id: asset::TrailAppearanceId,
) -> Result<Option<beam::TrailAppearanceId>, Fault> {
    let asset::TrailAppearanceId(index) = id;
    let trail = trails.get(usize::from(index)).ok_or(Fault::Trail)?;
    Ok(match trail {
        asset::TrailAppearance::PowerBeam(_) => Some(beam::TrailAppearanceId::PowerBeam(id)),
        asset::TrailAppearance::Inactive => None,
    })
}

pub(crate) fn draw_pictures(
    sheet: &SpriteSheet,
    pictures: &[beam::PictureIntent],
) -> Result<SpriteDraw, Fault> {
    let mut draw = SpriteDraw::default();
    for intent in pictures {
        let placed = PlacedSprite::bind(sheet, intent)?;
        draw.place(placed.map, wide_point(placed.screen));
    }
    Ok(draw)
}

fn sprite(sheet: &SpriteSheet, beam::PictureId(id): beam::PictureId) -> Result<&Spritemap, Fault> {
    sheet.sprite(SpriteId(id)).ok_or(Fault::Picture)
}

pub(crate) struct PlacedSprite<'a> {
    pub(crate) map: &'a Spritemap,
    pub(crate) screen: Pair<i16>,
}

impl<'a> PlacedSprite<'a> {
    fn bind(sheet: &'a SpriteSheet, intent: &beam::PictureIntent) -> Result<Self, Fault> {
        Ok(Self {
            map: sprite(sheet, intent.picture)?,
            screen: signed_point(intent.screen),
        })
    }
}

const fn signed_point(beam::ScreenCentre(point): beam::ScreenCentre) -> Pair<i16> {
    Pair {
        x: point.x.cast_signed(),
        y: point.y.cast_signed(),
    }
}

fn wide_point(point: Pair<i16>) -> Pair<i32> {
    Pair {
        x: i32::from(point.x),
        y: i32::from(point.y),
    }
}

pub(crate) fn screen_point(screen: beam::ScreenCentre) -> Pair<i32> {
    wide_point(signed_point(screen))
}

fn largest_radii(
    Pair {
        x: beam::Radius(widest),
        y: beam::Radius(tallest),
    }: Pair<beam::Radius>,
    Pair {
        x: beam::Radius(width),
        y: beam::Radius(height),
    }: Pair<beam::Radius>,
) -> Pair<beam::Radius> {
    Pair {
        x: beam::Radius(widest.max(width)),
        y: beam::Radius(tallest.max(height)),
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
