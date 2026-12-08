use crate::explosion::state::{
    AsteroidField, BackdropFrame, BurstId, ExplosionScene, ExplosionStage, ExplosionState,
    PictureColours, SpriteDrawing,
};
use render::budget::{self, Placing};
use render::plane::whole_pixel;
use render::sprite::{
    SpriteClip, SpriteColours, SpriteDrawRequest, SpriteFrame, SpriteFrameOrder, SpriteLayer,
    SpritePicture, SpriteRank, frame,
};
use types::Pair;

use crate::explosion::{bursts, sky};

const LARGE_ASTEROIDS_RANK: SpriteRank = SpriteRank::of::<0>();
const BURSTS_RANK: SpriteRank = SpriteRank::of::<1>();
const SMALL_ASTEROIDS_PLACE: u16 = 2;
const BACKGROUND_PLACE: u16 = 3;
const SMALL_ASTEROIDS_RANK: SpriteRank = SpriteRank::of::<SMALL_ASTEROIDS_PLACE>();
const BACKGROUND_RANK: SpriteRank = SpriteRank::of::<BACKGROUND_PLACE>();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawSubject {
    LargeAsteroids,
    Burst(BurstId),
    SmallAsteroids,
    Backdrop(BackdropFrame),
}

impl DrawSubject {
    const fn rank(self) -> SpriteRank {
        match self {
            Self::LargeAsteroids => LARGE_ASTEROIDS_RANK,
            Self::Burst(_) => BURSTS_RANK,
            Self::SmallAsteroids => SMALL_ASTEROIDS_RANK,
            Self::Backdrop(_) => BACKGROUND_RANK,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneDraw<'scene> {
    pub subject: DrawSubject,
    pub drawing: &'scene SpriteDrawing,
    pub place: Pair<i16>,
    pub colours: &'scene PictureColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OriginOutsideRows {
    pub subject: DrawSubject,
    pub row: i16,
}

pub fn draws<'scene>(
    state: &ExplosionState,
    scene: &'scene ExplosionScene,
) -> Result<Vec<SceneDraw<'scene>>, OriginOutsideRows> {
    if matches!(state.stage, ExplosionStage::Pending(_)) {
        return Ok(Vec::new());
    }
    let sky = &scene.sky;
    let asteroids = |field: AsteroidField, subject: DrawSubject| SceneDraw {
        subject,
        drawing: &sky.asteroids[field].drawing,
        place: Pair {
            x: whole_pixel(state.asteroids[field]),
            y: sky.asteroids[field].start.y,
        },
        colours: &sky.palette,
    };
    let shown_bursts = state.bursts.iter().filter_map(|burst| {
        let track = &scene.tracks[burst.id.group];
        bursts::shown_drawing(track, burst.cursor).map(|drawing| SceneDraw {
            subject: DrawSubject::Burst(burst.id),
            drawing,
            place: Pair {
                x: whole_pixel(burst.position.x),
                y: whole_pixel(burst.position.y),
            },
            colours: &track.palette,
        })
    });
    let backdrop = sky::backdrop_frame(state.age);
    let background = SceneDraw {
        subject: DrawSubject::Backdrop(backdrop),
        drawing: &sky.backdrop.drawings[backdrop],
        place: sky.backdrop.place,
        colours: &sky.palette,
    };
    core::iter::once(asteroids(AsteroidField::Large, DrawSubject::LargeAsteroids))
        .chain(shown_bursts)
        .chain([
            asteroids(AsteroidField::Small, DrawSubject::SmallAsteroids),
            background,
        ])
        .map(SceneDraw::within_rows)
        .collect()
}

#[must_use]
pub fn sprite_frame(draws: &[SceneDraw<'_>], sprite_budget: budget::Rules) -> SpriteFrame {
    let requests: Vec<SpriteDrawRequest<'_>> = draws.iter().map(SceneDraw::request).collect();
    frame(
        sprite_budget,
        &SpriteFrameOrder::ANY_OTHER_SCREEN,
        &requests,
    )
}

impl<'scene> SceneDraw<'scene> {
    fn within_rows(self) -> Result<Self, OriginOutsideRows> {
        match u8::try_from(self.place.y) {
            Ok(_) => Ok(self),
            Err(_) => Err(OriginOutsideRows {
                subject: self.subject,
                row: self.place.y,
            }),
        }
    }

    const fn request(&self) -> SpriteDrawRequest<'scene> {
        SpriteDrawRequest {
            layer: SpriteLayer::SceneObjects,
            rank: self.subject.rank(),
            figure: &self.drawing.figure,
            place: self.place,
            colours: SpriteColours::Replaced(self.colours.row),
            art_base: SpritePicture::FIRST,
            placing: Placing::Capped,
            clip: SpriteClip::Parks,
            window: None,
        }
    }
}
