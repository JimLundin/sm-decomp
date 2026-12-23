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

    const fn request(&self, rank: SpriteRank) -> SpriteDrawRequest<'scene> {
        SpriteDrawRequest {
            rank,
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
        self.draw_groups(state, &ordered)
            .flatten()
            .map(|draw| draw.describe())
            .collect()
    }

    pub(super) fn publish_picture(
        &self,
        state: &ExplosionState,
        sprite_budget: budget::Rules,
    ) -> Result<(Vec<SceneDrawDescription>, PublishedPicture), ExplosionRefusal> {
        let mut descriptions = Vec::new();
        let mut requests = Vec::new();
        let ranked =
            self.draw_groups(state, &state.bursts)
                .enumerate()
                .flat_map(|(index, group)| {
                    let rank = u8::try_from(index)
                        .ok()
                        .and_then(SpriteRank::new)
                        .unwrap_or(SpriteRank::of::<0>());
                    group.map(move |draw| (draw, rank))
                });
        for (draw, rank) in ranked {
            descriptions.push(draw.describe()?);
            requests.push(draw.request(rank));
        }
        let picture = PublishedPicture {
            sprite_frame: sprite::frame(
                sprite_budget,
                &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
                &requests,
            ),
            plane: transform(state.pose),
        };
        Ok((descriptions, picture))
    }

    fn draw_groups<'scene>(
        &'scene self,
        state: &ExplosionState,
        ordered_bursts: &'scene [Burst],
    ) -> impl Iterator<Item = impl Iterator<Item = SceneDraw<'scene>>> {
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

        let shown_burst = |burst: &Burst| self.draw_burst(burst);
        let background = SceneDraw {
            subject: DrawSubject::Backdrop(backdrop),
            drawing: &sky.backdrop.drawings[backdrop],
            place: sky.backdrop.place,
            colours: &sky.palette,
        };
        let single = |draw| (Some(draw), &[][..]);
        [
            single(asteroid(AsteroidField::Large, DrawSubject::LargeAsteroids)),
            (None, ordered_bursts),
            single(asteroid(AsteroidField::Small, DrawSubject::SmallAsteroids)),
            single(background),
        ]
        .into_iter()
        .map(move |(fixed, bursts)| {
            fixed
                .into_iter()
                .chain(bursts.iter().filter_map(shown_burst))
        })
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
