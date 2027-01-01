use data::assets::projectile;
use data::assets::samus::{SpriteId, SpriteSheet, map};
use data::pose::PoseId;
use data::spritemap::Spritemap;
use enum_map::EnumMap;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerContent {
    assets: projectile::Content,
    model: projectiles::PowerBeam,
    largest_radius: Pair<projectiles::Radius>,
}

#[derive(serde::Serialize)]
struct PowerWire<'content> {
    assets: &'content projectile::Content,
}

impl serde::Serialize for PowerContent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        PowerWire {
            assets: &self.assets,
        }
        .serialize(serializer)
    }
}

impl PowerContent {
    pub fn new(assets: projectile::Content) -> Result<Self, Fault> {
        let source = &assets.power;
        let clips = projectile::FLIGHT_HEADINGS
            .into_iter()
            .map(projectile::PowerClipId::Flight)
            .chain([projectile::PowerClipId::Impact])
            .map(|kind| {
                Ok((
                    projectiles::ClipId::PowerBeam(kind),
                    power_clip(source, kind)?,
                ))
            })
            .collect::<Result<projectiles::ClipLibrary, Fault>>()?;
        let model = projectiles::PowerBeam {
            damage: source.damage,
            flying_clips: EnumMap::from_fn(flight_clip),
            impact_clip: projectiles::ClipId::PowerBeam(projectile::PowerClipId::Impact),
            clips,
        };
        let largest_radius = model.clips.values().flat_map(|clip| &clip.frames).fold(
            Pair {
                x: projectiles::Radius(0),
                y: projectiles::Radius(0),
            },
            |largest, frame| largest_radii(largest, frame.radius),
        );
        Ok(Self {
            assets,
            model,
            largest_radius,
        })
    }

    pub(crate) const fn largest_radius(&self) -> Pair<projectiles::Radius> {
        self.largest_radius
    }
    pub fn validate_state(&self, state: &projectiles::State) -> Result<(), Fault> {
        match state
            .exhaust
            .iter()
            .find(|puff| !matches!(puff, projectiles::ExhaustSlot::Free))
        {
            Some(_) => Err(Fault::Applicability),
            None => Ok(()),
        }?;
        for shot in state.slots.values() {
            self.validate_shot(shot)?;
        }
        let flying = state
            .slots
            .values()
            .find(|shot| matches!(shot, projectiles::ShotState::Flying { .. }));
        match (state.count, flying) {
            (projectiles::ShotCount(0), Some(_)) => Err(Fault::Applicability),
            _ => Ok(()),
        }
    }

    fn validate_shot(&self, shot: &projectiles::ShotState) -> Result<(), Fault> {
        match shot {
            projectiles::ShotState::Flying { body, .. } => {
                self.validate_shot_body(body, self.model.flying_clips[body.heading])
            }
            projectiles::ShotState::Impact { body } => {
                self.validate_shot_body(body, self.model.impact_clip)
            }
            projectiles::ShotState::Free { .. } => Ok(()),
        }
    }

    fn validate_shot_body(
        &self,
        body: &projectiles::ShotBody,
        expected: projectiles::ClipId,
    ) -> Result<(), Fault> {
        match body.kind {
            projectiles::ShotKind::Beam => Ok(()),
            projectiles::ShotKind::Missile(_) => Err(Fault::Applicability),
        }?;
        let _ = Some(body.clip)
            .filter(|&clip| clip == expected)
            .and_then(|clip| self.model.clips.get(&clip))
            .filter(|clip| body.next_frame.index() <= clip.frames.len())
            .ok_or(Fault::Content)?;
        if let Some(picture) = body.picture {
            let _ = sprite(&self.assets.power.sheet, picture)?;
        }
        if let Some(appearance) = body.trail_appearance {
            let _ = self.trail(appearance)?;
        }
        Ok(())
    }

    fn trail(&self, id: projectiles::TrailAppearanceId) -> Result<projectile::TrailOffsets, Fault> {
        let projectiles::TrailAppearanceId::PowerBeam(projectiles::PowerTrailId(index)) = id else {
            return Err(Fault::Trail);
        };
        match self.assets.power.trails.get(usize::from(index)) {
            Some(&projectile::TrailAppearance::PowerBeam(offsets)) => Ok(offsets),
            Some(projectile::TrailAppearance::Inactive) | None => Err(Fault::Trail),
        }
    }

    pub(crate) fn flying_art(
        &self,
        pictures: &[projectiles::PictureIntent],
    ) -> Result<Vec<PlacedSprite<'_>>, Fault> {
        let sheet = &self.assets.power.sheet;
        pictures
            .iter()
            .map(|intent| PlacedSprite::bind(sheet, intent.picture, intent.screen))
            .collect()
    }

    #[must_use]
    pub const fn model(&self) -> &projectiles::PowerBeam {
        &self.model
    }

    pub fn muzzle(&self, pose: PoseId) -> Result<projectiles::Muzzle, Fault> {
        let key = map::MAP
            .iter()
            .find(|entry| entry.id == pose)
            .ok_or(Fault::Muzzle)?
            .key;
        self.muzzle_for(key)
    }

    pub fn muzzle_for(&self, pose: player::pose::Pose) -> Result<projectiles::Muzzle, Fault> {
        let muzzle = self.assets.muzzle(pose).ok_or(Fault::Muzzle)?;
        Ok(projectiles::Muzzle {
            aim: muzzle.aim,
            lift: u64::from(muzzle.lift),
            stationary: model_offsets(&muzzle.stationary),
            moving: model_offsets(&muzzle.moving),
        })
    }
}

pub(crate) fn projectile_clip(
    clip: &projectile::Clip,
    sheet: &SpriteSheet,
    mut trail: impl FnMut(
        projectile::PowerTrailId,
    ) -> Result<Option<projectiles::TrailAppearanceId>, Fault>,
) -> Result<projectiles::Clip, Fault> {
    let frames = clip
        .frames
        .iter()
        .map(|&frame| projectile_frame(frame, sheet, &mut trail))
        .collect::<Result<Vec<projectiles::Frame>, Fault>>()?;
    if !frames.is_empty() && clip.end.can_fit(frames.len()) {
        Ok(projectiles::Clip {
            frames,
            ending: clip.end,
        })
    } else {
        Err(Fault::Content)
    }
}

fn power_clip(
    source: &projectile::PowerBeam,
    kind: projectile::PowerClipId,
) -> Result<projectiles::Clip, Fault> {
    projectile_clip(source.clip(kind), &source.sheet, |id| {
        power_appearance(&source.trails, id)
    })
}

fn projectile_frame(
    frame: projectile::Frame,
    sheet: &SpriteSheet,
    trail: &mut impl FnMut(
        projectile::PowerTrailId,
    ) -> Result<Option<projectiles::TrailAppearanceId>, Fault>,
) -> Result<projectiles::Frame, Fault> {
    let SpriteId(picture) = frame.picture;
    let _ = sheet.sprite(frame.picture).ok_or(Fault::Picture)?;
    let trail_appearance = trail(frame.trail_appearance)?;
    Ok(projectiles::Frame {
        hold: frame.hold,
        picture: projectiles::PictureId(picture),
        radius: frame.radius,
        trail_appearance,
    })
}

fn power_appearance(
    trails: &[projectile::TrailAppearance],
    id: projectile::PowerTrailId,
) -> Result<Option<projectiles::TrailAppearanceId>, Fault> {
    let projectile::PowerTrailId(index) = id;
    let trail = trails.get(usize::from(index)).ok_or(Fault::Trail)?;
    Ok(match trail {
        projectile::TrailAppearance::PowerBeam(_) => {
            Some(projectiles::TrailAppearanceId::PowerBeam(id))
        }
        projectile::TrailAppearance::Inactive => None,
    })
}

pub(crate) fn draw_pictures(
    sheet: &SpriteSheet,
    pictures: &[projectiles::PictureIntent],
) -> Result<Vec<render::sprite::SpriteDrawRequest>, Fault> {
    let requests = pictures
        .iter()
        .map(|intent| shot_request(sheet, intent))
        .collect::<Result<Vec<_>, _>>()?;
    crate::exact::sprites::requests::mapped_run(requests).map_err(|_| Fault::Picture)
}

fn shot_request(
    sheet: &SpriteSheet,
    intent: &projectiles::PictureIntent,
) -> Result<render::sprite::SpriteDrawRequest, Fault> {
    let placed = PlacedSprite::bind(sheet, intent.picture, intent.screen)?;
    Ok(render::sprite::SpriteDrawRequest::unclipped(
        render::sprite::SpriteLayer::SamusShots,
        placed.map.wrapping_figure().ok_or(Fault::Picture)?,
        placed.screen,
        render::budget::Placing::Wrapping,
    ))
}

fn sprite(
    sheet: &SpriteSheet,
    projectiles::PictureId(id): projectiles::PictureId,
) -> Result<&Spritemap, Fault> {
    sheet.sprite(SpriteId(id)).ok_or(Fault::Picture)
}

pub(crate) struct PlacedSprite<'a> {
    pub(crate) map: &'a Spritemap,
    pub(crate) screen: Pair<i16>,
}

impl PlacedSprite<'_> {
    fn bind(
        sheet: &SpriteSheet,
        picture: projectiles::PictureId,
        screen: projectiles::ScreenCentre,
    ) -> Result<PlacedSprite<'_>, Fault> {
        Ok(PlacedSprite {
            map: sprite(sheet, picture)?,
            screen: signed_point(screen),
        })
    }
}

const fn signed_point(projectiles::ScreenCentre(point): projectiles::ScreenCentre) -> Pair<i16> {
    Pair {
        x: point.x.cast_signed(),
        y: point.y.cast_signed(),
    }
}

pub(crate) const fn screen_point(screen: projectiles::ScreenCentre) -> Pair<i16> {
    signed_point(screen)
}

fn largest_radii(
    Pair {
        x: projectiles::Radius(widest),
        y: projectiles::Radius(tallest),
    }: Pair<projectiles::Radius>,
    Pair {
        x: projectiles::Radius(width),
        y: projectiles::Radius(height),
    }: Pair<projectiles::Radius>,
) -> Pair<projectiles::Radius> {
    Pair {
        x: projectiles::Radius(widest.max(width)),
        y: projectiles::Radius(tallest.max(height)),
    }
}

const fn flight_clip(heading: FiringDirection) -> projectiles::ClipId {
    projectiles::ClipId::PowerBeam(projectile::PowerClipId::Flight(heading))
}

fn model_offsets(
    values: &EnumMap<FiringDirection, projectile::Offset>,
) -> EnumMap<FiringDirection, projectiles::Offset> {
    EnumMap::from_array(values.as_array().map(model_offset))
}

fn model_offset(offset: projectile::Offset) -> projectiles::Offset {
    projectiles::Offset {
        x: i64::from(offset.x),
        y: i64::from(offset.y),
    }
}
