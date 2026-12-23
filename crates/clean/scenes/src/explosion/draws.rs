use core::iter::once;

use crate::explosion::state::{
    AsteroidField, Burst, ExplosionScene, ExplosionStage, ExplosionState, PictureColours,
    SpriteDrawing,
};
use render::budget::{self, Placing};
use render::plane::{transform, whole_pixel};
use render::sprite::{
    self, SpriteClip, SpriteColours, SpriteDrawRequest, SpriteFrameOrder, SpriteLayer, SpriteRank,
};
use types::Pair;

use super::report::{
    DrawSubject, ExplosionRefusal, OriginOutsideRows, PublishedPicture, SceneDrawDescription,
};
use super::{bursts, sky};

pub(super) struct FrameDraws {
    pub(super) draws: Vec<SceneDrawDescription>,
    pub(super) picture: Option<PublishedPicture>,
}

const LARGE_ASTEROID_RANK: u16 = 0;
const BURST_RANK: u16 = 1;
const SMALL_ASTEROID_RANK: u16 = 2;
const BACKDROP_RANK: u16 = 3;

impl DrawSubject {
    const fn rank(self) -> SpriteRank {
        match self {
            Self::LargeAsteroids => SpriteRank::of::<LARGE_ASTEROID_RANK>(),
            Self::Burst(_) => SpriteRank::of::<BURST_RANK>(),
            Self::SmallAsteroids => SpriteRank::of::<SMALL_ASTEROID_RANK>(),
            Self::Backdrop(_) => SpriteRank::of::<BACKDROP_RANK>(),
        }
    }
}

struct SceneDraw<'scene> {
    subject: DrawSubject,
    drawing: &'scene SpriteDrawing,
    place: Pair<i16>,
    colours: &'scene PictureColours,
}

impl<'scene> SceneDraw<'scene> {
    fn describe(&self) -> Result<SceneDrawDescription, ExplosionRefusal> {
        let row = self.place.y;
        let _ = u8::try_from(row).map_err(|_| {
            ExplosionRefusal::OriginOutsideRows(OriginOutsideRows {
                subject: self.subject,
                row,
            })
        })?;
        Ok(SceneDrawDescription {
            subject: self.subject,
            drawing: self.drawing.reference.clone(),
            place: self.place,
            colours: self.colours.clone(),
        })
    }

    const fn request(&self) -> SpriteDrawRequest<'scene> {
        SpriteDrawRequest {
            rank: self.subject.rank(),
            colours: SpriteColours::Replaced(self.colours.row),
            clip: SpriteClip::Parks,
            ..SpriteDrawRequest::unclipped(
                SpriteLayer::SceneObjects,
                &self.drawing.figure,
                self.place,
                Placing::Capped,
            )
        }
    }
}

impl ExplosionScene {
    pub fn held_draws(
        &self,
        state: &ExplosionState,
    ) -> Result<Vec<SceneDrawDescription>, ExplosionRefusal> {
        bursts::validate(&state.bursts, Some(&self.tracks))?;
        self.describe_admitted_draws(state)
    }

    pub(super) fn describe_admitted_draws(
        &self,
        state: &ExplosionState,
    ) -> Result<Vec<SceneDrawDescription>, ExplosionRefusal> {
        if matches!(state.stage, ExplosionStage::Pending(_)) {
            return Ok(Vec::new());
        }
        let mut ordered = state.bursts.clone();
        bursts::sort_frontmost_first(&mut ordered);
        self.draws(state, &ordered)
            .map(|draw| draw.describe())
            .collect()
    }

    pub(super) fn publish_picture(
        &self,
        state: &ExplosionState,
        sprite_budget: budget::Rules,
    ) -> Result<FrameDraws, ExplosionRefusal> {
        let mut descriptions = Vec::new();
        let mut requests = Vec::new();
        for draw in self.draws(state, &state.bursts) {
            descriptions.push(draw.describe()?);
            requests.push(draw.request());
        }
        let picture = PublishedPicture {
            sprite_frame: sprite::frame(
                sprite_budget,
                &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
                &requests,
            ),
            plane: transform(state.pose),
        };
        Ok(FrameDraws {
            draws: descriptions,
            picture: Some(picture),
        })
    }

    fn draws<'scene>(
        &'scene self,
        state: &ExplosionState,
        ordered_bursts: &'scene [Burst],
    ) -> impl Iterator<Item = SceneDraw<'scene>> {
        let sky = &self.sky;
        let asteroid = |field: AsteroidField, subject| {
            let content = &sky.asteroids[field];
            SceneDraw {
                subject,
                drawing: &content.drawing,
                place: Pair {
                    x: whole_pixel(state.asteroids[field]),
                    y: content.start.y,
                },
                colours: &sky.palette,
            }
        };
        let backdrop = sky::backdrop_frame(state.age);

        let background = SceneDraw {
            subject: DrawSubject::Backdrop(backdrop),
            drawing: &sky.backdrop.drawings[backdrop],
            place: sky.backdrop.place,
            colours: &sky.palette,
        };
        let large = asteroid(AsteroidField::Large, DrawSubject::LargeAsteroids);
        let small = asteroid(AsteroidField::Small, DrawSubject::SmallAsteroids);
        let bursts = ordered_bursts
            .iter()
            .filter_map(|burst| self.draw_burst(burst));
        once(large).chain(bursts).chain([small, background])
    }

    fn draw_burst(&self, burst: &Burst) -> Option<SceneDraw<'_>> {
        let track = &self.tracks[burst.id.group];
        Some(SceneDraw {
            subject: DrawSubject::Burst(burst.id),
            drawing: bursts::shown_drawing(track, burst.cursor)?,
            place: Pair {
                x: whole_pixel(burst.position.x),
                y: whole_pixel(burst.position.y),
            },
            colours: &track.palette,
        })
    }
}
