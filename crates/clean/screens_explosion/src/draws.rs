//! Spec: `SceneDrawOrder`. The scene's sprite draws, in the one order it draws them, first in
//! front: the large asteroids, each live burst showing a picture, the small asteroids, then the
//! purple background. Each draw places its pieces on the sprite plane or hides them.

use types::Pair;
use types::explosion::{
    AsteroidField, BackdropFrame, BurstId, DrawingReference, ExplosionScene, ExplosionStage,
    ExplosionState, PictureColours, PieceOffset, ScreenPoint, SpriteDrawing,
};
use types::sprite_budget::{Draw, Pieces};

use crate::{bursts, sky};

/// Spec: `SceneDrawOrder`. The sprite plane is 512 columns wide; a piece's column wraps there.
const SPRITE_PLANE_COLUMNS: i32 = 512;
/// Spec: `SceneDrawOrder`. The highest row a piece's top shows at; above it the piece hides.
const HIGHEST_SHOWN_ROW: i16 = -32;
/// Spec: `SceneDrawOrder`. The first row below the shown rows; a piece whose top is here or
/// lower hides.
const FIRST_ROW_BELOW: i16 = 224;

/// What a draw shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawSubject {
    /// The large asteroids.
    LargeAsteroids,
    /// A live burst.
    Burst(BurstId),
    /// The small asteroids.
    SmallAsteroids,
    /// The purple background, at this one of its drawings.
    Backdrop(BackdropFrame),
}

/// Where a draw's origin is, in whole screen pixels. Its row is 0 to 255: a step whose picture
/// would put an origin on another row is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawOrigin {
    /// Rightward.
    pub column: i32,
    /// Downward, 0 to 255.
    pub row: u8,
}

/// A shown piece's column on the 512-wide sprite plane: 0 to 511.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneColumn(i32);

impl PlaneColumn {
    /// The column a piece reaches at this screen column, wrapped onto the sprite plane.
    #[must_use]
    pub const fn wrapped(column: i32) -> Self {
        Self(column.rem_euclid(SPRITE_PLANE_COLUMNS))
    }

    /// Its column, 0 to 511.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }
}

/// A shown piece's top row: −32 to 223.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownRow(i16);

impl ShownRow {
    /// The row, if a piece whose top is here shows: −32 to 223.
    #[must_use]
    pub const fn new(row: i16) -> Option<Self> {
        if row >= HIGHEST_SHOWN_ROW && row < FIRST_ROW_BELOW {
            Some(Self(row))
        } else {
            None
        }
    }

    /// Its row, −32 to 223.
    #[must_use]
    pub const fn get(self) -> i16 {
        self.0
    }
}

/// Where one piece of a draw shows, or that it hides. A hidden piece still counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PiecePlace {
    /// It shows with its top left here.
    Shown {
        /// Its column on the sprite plane.
        column: PlaneColumn,
        /// Its top row.
        row: ShownRow,
    },
    /// Its top is off the top or the bottom of the screen: it shows nothing.
    Hidden,
}

/// One shown drawing of the scene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneDraw {
    /// What it shows.
    pub subject: DrawSubject,
    /// Its drawing.
    pub drawing: DrawingReference,
    /// Its origin.
    pub origin: DrawOrigin,
    /// The colours it draws with: the sky's, or its burst track's.
    pub colours: PictureColours,
    /// Its pieces in the drawing's order, hidden ones included.
    pub pieces: Vec<PiecePlace>,
}

impl SceneDraw {
    /// Spec: `SceneDrawOrder`. What the sprite budget receives for this draw: its count of
    /// pieces, placed `Capped`, so pieces past a full table don't show.
    #[must_use]
    pub fn budget(&self) -> Draw {
        Draw::Capped(Pieces(u16::try_from(self.pieces.len()).unwrap_or(u16::MAX)))
    }
}

/// Spec: `SceneDrawOrder`. A picture whose draw would have its origin outside rows 0 to 255;
/// the step that made it is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OriginOutsideRows {
    /// The draw.
    pub subject: DrawSubject,
    /// Where its origin would fall, in screen pixels downward.
    pub row: i32,
}

/// A drawing about to be drawn: what it shows, the drawing, where and in which colours.
struct DrawingAt<'scene> {
    subject: DrawSubject,
    drawing: &'scene SpriteDrawing,
    place: ScreenPoint,
    colours: &'scene PictureColours,
}

/// Spec: `SceneDrawOrder`. The draws of the picture `state` shows, first in front.
///
/// A pending scene draws nothing; once the pictures are placed it draws the large asteroids,
/// each live burst showing a picture front to back, the small asteroids and the purple
/// background's current drawing.
///
/// # Errors
///
/// A draw whose origin would be outside rows 0 to 255.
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
            x: state.asteroids[field],
            y: ScreenPoint::at_pixels(sky.asteroids[field].start).y,
        },
        colours: &sky.palette,
    };
    let shown_bursts = state.bursts.iter().filter_map(|burst| {
        let track = &scene.tracks[burst.id.group];
        bursts::shown_drawing(track, burst.age).map(|drawing| DrawingAt {
            subject: DrawSubject::Burst(burst.id),
            drawing,
            place: burst.position,
            colours: &track.palette,
        })
    });
    let backdrop = sky::backdrop_frame(state.age);
    let background = DrawingAt {
        subject: DrawSubject::Backdrop(backdrop),
        drawing: &sky.backdrop.drawings[backdrop],
        place: ScreenPoint::at_pixels(sky.backdrop.place),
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
    /// Spec: `SceneDrawOrder`. The drawing at its place rounded down to whole pixels, each
    /// piece placed from that origin; refused when the origin's row is outside 0 to 255.
    fn placed(self) -> Result<SceneDraw, OriginOutsideRows> {
        let column = self.place.x.whole_pixels();
        let row = self.place.y.whole_pixels();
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

/// Spec: `SceneDrawOrder`. A piece's top sits its offset below the draw's origin, and the
/// piece hides when that top is off the shown rows. A shown piece sits its offset right of the
/// origin, wrapped onto the 512-wide sprite plane.
fn piece_place(origin: DrawOrigin, offset: PieceOffset) -> PiecePlace {
    let top = i16::from(origin.row).wrapping_add(i16::from(offset.row));
    ShownRow::new(top).map_or(PiecePlace::Hidden, |row| PiecePlace::Shown {
        column: PlaneColumn::wrapped(origin.column.wrapping_add(i32::from(offset.column.get()))),
        row,
    })
}
