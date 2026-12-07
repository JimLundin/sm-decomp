use crate::explosion::state::{
    AsteroidField, BackdropFrame, BurstId, DrawingReference, ExplosionScene, ExplosionStage,
    ExplosionState, PictureColours, PieceOffset, SpriteDrawing,
};
use types::Pair;
use types::plane::whole_pixel;
use types::sprite_budget::{Draw, Pieces};

use crate::explosion::{bursts, sky};

const SPRITE_PLANE_COLUMNS: i32 = 512;
const HIGHEST_SHOWN_ROW: i16 = -32;
const FIRST_ROW_BELOW: i16 = 224;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawSubject {
    LargeAsteroids,
    Burst(BurstId),
    SmallAsteroids,
    Backdrop(BackdropFrame),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawOrigin {
    pub column: i32,
    pub row: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneColumn(i32);

impl PlaneColumn {
    #[must_use]
    pub const fn wrapped(column: i32) -> Self {
        Self(column.rem_euclid(SPRITE_PLANE_COLUMNS))
    }

    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownRow(i16);

impl ShownRow {
    #[must_use]
    pub const fn new(row: i16) -> Option<Self> {
        if row >= HIGHEST_SHOWN_ROW && row < FIRST_ROW_BELOW {
            Some(Self(row))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> i16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PiecePlace {
    Shown { column: PlaneColumn, row: ShownRow },
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneDraw {
    pub subject: DrawSubject,
    pub drawing: DrawingReference,
    pub origin: DrawOrigin,
    pub colours: PictureColours,
    pub pieces: Vec<PiecePlace>,
}

impl SceneDraw {
    #[must_use]
    pub fn budget(&self) -> Draw {
        Draw::Capped(Pieces(u16::try_from(self.pieces.len()).unwrap_or(u16::MAX)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OriginOutsideRows {
    pub subject: DrawSubject,
    pub row: i32,
}

struct DrawingAt<'scene> {
    subject: DrawSubject,
    drawing: &'scene SpriteDrawing,
    place: Pair<i16>,
    colours: &'scene PictureColours,
}

pub fn draws(
    state: &ExplosionState,
    scene: &ExplosionScene,
) -> Result<Vec<SceneDraw>, OriginOutsideRows> {
    if matches!(state.stage, ExplosionStage::Pending(_)) {
        return Ok(Vec::new());
    }
    let sky = &scene.sky;
    let asteroids = |field: AsteroidField, subject: DrawSubject| DrawingAt {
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
        bursts::shown_drawing(track, burst.cursor).map(|drawing| DrawingAt {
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
    let background = DrawingAt {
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
        .map(DrawingAt::placed)
        .collect()
}

impl DrawingAt<'_> {
    fn placed(self) -> Result<SceneDraw, OriginOutsideRows> {
        let column = i32::from(self.place.x);
        let row = i32::from(self.place.y);
        let origin = DrawOrigin {
            column,
            row: u8::try_from(row).map_err(|_| OriginOutsideRows {
                subject: self.subject,
                row,
            })?,
        };
        Ok(SceneDraw {
            subject: self.subject,
            drawing: self.drawing.reference.clone(),
            origin,
            colours: self.colours.clone(),
            pieces: self
                .drawing
                .pieces
                .iter()
                .map(|&offset| piece_place(origin, offset))
                .collect(),
        })
    }
}

fn piece_place(origin: DrawOrigin, offset: PieceOffset) -> PiecePlace {
    let top = i16::from(origin.row).wrapping_add(i16::from(offset.row));
    ShownRow::new(top).map_or(PiecePlace::Hidden, |row| PiecePlace::Shown {
        column: PlaneColumn::wrapped(origin.column.wrapping_add(i32::from(offset.column.get()))),
        row,
    })
}
