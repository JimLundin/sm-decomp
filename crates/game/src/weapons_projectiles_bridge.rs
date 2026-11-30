use data::assets::projectile as asset;
use data::assets::samus::map;
use data::pose::PoseId;
use enum_map::EnumMap;
use std::collections::BTreeMap;
use types::FiringDirection;
use weapons_projectiles as beam;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Content,
    Muzzle,
    Picture,
    Trail,
    World,
    Applicability,
}

#[derive(Clone, Debug)]
pub struct PowerContent {
    assets: asset::Content,
    model: beam::PowerBeam,
}
impl PartialEq for PowerContent {
    fn eq(&self, other: &Self) -> bool {
        self.assets == other.assets
    }
}
impl Eq for PowerContent {}

#[must_use]
pub const fn heading(value: FiringDirection) -> beam::Heading {
    match value {
        FiringDirection::UpFacingRight => beam::Heading::UpFacingRight,
        FiringDirection::UpRight => beam::Heading::UpRight,
        FiringDirection::Right => beam::Heading::Right,
        FiringDirection::DownRight => beam::Heading::DownRight,
        FiringDirection::DownFacingRight => beam::Heading::DownFacingRight,
        FiringDirection::DownFacingLeft => beam::Heading::DownFacingLeft,
        FiringDirection::DownLeft => beam::Heading::DownLeft,
        FiringDirection::Left => beam::Heading::Left,
        FiringDirection::UpLeft => beam::Heading::UpLeft,
        FiringDirection::UpFacingLeft => beam::Heading::UpFacingLeft,
    }
}

#[must_use]
pub const fn firing_direction(value: beam::Heading) -> FiringDirection {
    match value {
        beam::Heading::UpFacingRight => FiringDirection::UpFacingRight,
        beam::Heading::UpRight => FiringDirection::UpRight,
        beam::Heading::Right => FiringDirection::Right,
        beam::Heading::DownRight => FiringDirection::DownRight,
        beam::Heading::DownFacingRight => FiringDirection::DownFacingRight,
        beam::Heading::DownFacingLeft => FiringDirection::DownFacingLeft,
        beam::Heading::DownLeft => FiringDirection::DownLeft,
        beam::Heading::Left => FiringDirection::Left,
        beam::Heading::UpLeft => FiringDirection::UpLeft,
        beam::Heading::UpFacingLeft => FiringDirection::UpFacingLeft,
    }
}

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
        let mut clips = BTreeMap::new();
        let kinds = asset::FLIGHT_HEADINGS
            .into_iter()
            .map(asset::ClipId::Flight)
            .chain([asset::ClipId::Impact]);
        for kind in kinds {
            let source_clip = source.clip(kind);
            if source_clip.frames.is_empty() {
                return Err(Fault::Content);
            }
            let frames = source_clip
                .frames
                .iter()
                .map(|frame| {
                    source
                        .sheet
                        .sprites
                        .get(usize::from(frame.picture.0))
                        .ok_or(Fault::Picture)?;
                    let trail = source
                        .trails
                        .get(usize::from(frame.trail_appearance.0))
                        .ok_or(Fault::Trail)?;
                    Ok(beam::Frame {
                        hold: beam::FrameHold::new(frame.hold.updates()).ok_or(Fault::Content)?,
                        picture: picture(frame.picture.0),
                        radius: beam::Axes {
                            x: beam::Radius(frame.radius.x),
                            y: beam::Radius(frame.radius.y),
                        },
                        trail_appearance: match trail {
                            asset::TrailAppearance::PowerBeam(_) => {
                                Some(appearance(frame.trail_appearance.0))
                            }
                            asset::TrailAppearance::Inactive => None,
                        },
                    })
                })
                .collect::<Result<Vec<_>, Fault>>()?;
            let ending = match source_clip.end {
                asset::ClipEnd::Remove => beam::ClipEnding::Remove,
                asset::ClipEnd::RepeatFrom(at) => beam::ClipEnding::RepeatFrom(
                    beam::ClipFrame::new(usize::from(at.0), frames.len()).ok_or(Fault::Content)?,
                ),
            };
            clips.insert(clip_id(kind), beam::Clip { frames, ending });
        }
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
            let body = match shot {
                beam::ShotState::Free { .. } => continue,
                beam::ShotState::Flying { body, .. } => {
                    flying = true;
                    body
                }
                beam::ShotState::Impact { body } => body,
            };
            if body.kind != beam::ShotKind::Beam {
                return Err(Fault::Applicability);
            }
            let expected_clip = match shot {
                beam::ShotState::Flying { body, .. } => &self.model.flying_clips[body.heading],
                beam::ShotState::Impact { .. } => &self.model.impact_clip,
                beam::ShotState::Free { .. } => return Err(Fault::Content),
            };
            if &body.clip != expected_clip {
                return Err(Fault::Content);
            }
            let clip = self.model.clips.get(&body.clip).ok_or(Fault::Content)?;
            if body.next_frame.index() > clip.frames.len() {
                return Err(Fault::Content);
            }
            if let Some(picture) = &body.picture {
                self.picture(picture)?;
            }
            if let Some(appearance) = &body.trail_appearance {
                self.trail(appearance)?;
            }
        }
        if flying && state.count.0 == 0 {
            return Err(Fault::Applicability);
        }
        Ok(())
    }

    fn picture(&self, id: &beam::PictureId) -> Result<&data::spritemap::Spritemap, Fault> {
        let index = id.0.parse::<usize>().map_err(|_| Fault::Picture)?;
        self.assets
            .power
            .sheet
            .sprites
            .get(index)
            .ok_or(Fault::Picture)
    }
    fn trail(&self, id: &beam::TrailAppearanceId) -> Result<asset::TrailOffsets, Fault> {
        let index = id.0.parse::<usize>().map_err(|_| Fault::Trail)?;
        match self.assets.power.trails.get(index) {
            Some(asset::TrailAppearance::PowerBeam(offsets)) => Ok(*offsets),
            Some(asset::TrailAppearance::Inactive) | None => Err(Fault::Trail),
        }
    }

    pub fn draw(
        &self,
        pictures: &[beam::PictureIntent],
    ) -> Result<crate::intent::SpriteDraw, Fault> {
        let mut draw = crate::intent::SpriteDraw::default();
        for picture in pictures {
            draw.place(
                self.picture(&picture.picture)?,
                types::Pair {
                    x: i32::from(picture.screen.0.x.cast_signed()),
                    y: i32::from(picture.screen.0.y.cast_signed()),
                },
            );
        }
        Ok(draw)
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

    pub fn muzzle_for(&self, pose: types::Pose) -> Result<beam::Muzzle, Fault> {
        let muzzle = self.assets.muzzle(pose).ok_or(Fault::Muzzle)?;
        let aim = match muzzle.aim {
            asset::MuzzleAim::Forbidden => beam::MuzzleAim::Forbidden,
            asset::MuzzleAim::PreviousAim => beam::MuzzleAim::PreviousAim,
            asset::MuzzleAim::Aimed(h) => beam::MuzzleAim::Aimed(heading(h)),
        };
        let offsets = |values: &asset::Headings<asset::Offset>| {
            EnumMap::from_fn(|h| {
                let offset = values.get(firing_direction(h));
                beam::Offset {
                    x: i64::from(offset.x),
                    y: i64::from(offset.y),
                }
            })
        };
        Ok(beam::Muzzle {
            aim,
            lift: u64::from(muzzle.lift),
            stationary: offsets(&muzzle.stationary),
            moving: offsets(&muzzle.moving),
        })
    }
}
