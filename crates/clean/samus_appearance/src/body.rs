//! Her ordinary body picture: outside the elevator's locked drawing, each ordinary room drawing
//! that has her body shows the picture of her figure's displayed step.

use core::num;

use types::sprite_budget::Placing;
use types::{Pair, Px};

use crate::clip::Step;
use crate::dust::RoomPoint;
use crate::elevator::{ArtDisplacement, BodyObject, BodyPiece, ObjectSize, ObjectStyle, ShaftView};
use crate::inputs::Figure;

/// Spec: `OrdinaryBodyPicture`. Her look: her figure and the displayed step of its clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyLook {
    /// Her figure: her pose with the sprite she is drawn in.
    pub figure: Figure,
    /// The step her clip displays, counted from 0. Drawing reads it without advancing its hold.
    pub step: Step,
}

/// Spec: `OrdinaryBodyPicture`. The piece drawn at her chest: always small, placed left of and
/// above her unprojected centre by its offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestPiece {
    /// Whole pixels left of her centre.
    pub left: i32,
    /// Whole pixels above her centre.
    pub up: i32,
    /// The tile it shows.
    pub tile: u16,
    /// Its palette selection.
    pub palette: u8,
    /// Its draw priority.
    pub priority: u8,
    /// Whether it is flipped on each axis.
    pub flips: Pair<bool>,
}

/// Spec: `OrdinaryBodyPicture`. The content of one figure's step: its art displacement and the
/// parts it has, each optional. A map lists its pieces in drawing order, each offset from the
/// art origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepPicture {
    /// Vertical displacement of the art origin from her centre, positive below it.
    pub displacement: ArtDisplacement,
    /// The upper map, drawn first.
    pub upper: Option<Vec<BodyPiece>>,
    /// The chest piece, drawn between the two maps.
    pub chest: Option<ChestPiece>,
    /// The lower map, drawn last.
    pub lower: Option<Vec<BodyPiece>>,
}

/// Her body content, as the importer supplies it.
pub trait BodyContent {
    /// The picture of `look`, or none where the content has no picture for its figure or step.
    fn step_picture(&self, look: &BodyLook) -> Option<&StepPicture>;
    /// The vertical half-size of `figure`'s body in room pixels (`DustArrives`), or none where
    /// the content lacks it.
    fn half_height(&self, figure: &Figure) -> Option<u16>;
}

/// Spec: `OrdinaryBodyPicture`. The rotating elevator room's view: the shaft's pivot and the
/// view carried into the turn, before the shaft's late tilt step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RotatingView {
    /// The shaft's pivot in the room.
    pub pivot: RoomPoint,
    /// The view carried into the turn.
    pub view: ShaftView,
}

/// Spec: `OrdinaryBodyPicture`. One drawing of her body: her look as her frame leaves it, her
/// room centre, the layer origin at drawing and, in the rotating elevator room, its view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyDrawing {
    /// Her figure and displayed step.
    pub look: BodyLook,
    /// Her centre in the room, from movement.
    pub centre: RoomPoint,
    /// The layer origin at drawing, from the camera.
    pub layer_origin: RoomPoint,
    /// The rotating room's view, or none outside it.
    pub rotating: Option<RotatingView>,
}

/// A body piece placed on screen, in signed whole pixels, -32,768 to 32,767.
pub type ScreenPiece = BodyObject<Pair<i16>>;

/// Spec: `OrdinaryBodyPicture`. One draw of her body, handed on to the sprite budget with its
/// placing: a map's pieces `Wrapping`, the chest piece `Lone`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyDraw {
    /// How the sprite budget places the draw.
    pub placing: Placing,
    /// Its pieces in drawing order, at their screen positions with their styles.
    pub pieces: Vec<ScreenPiece>,
}

/// Spec: `OrdinaryBodyPicture`. The look the content has no picture for. It is reported at the
/// drawing as a drawing with no pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingLook(pub BodyLook);

/// Room pixels wrap at 65,536: the low 16 bits of `value`.
const fn room_pixels(value: i64) -> Px {
    let [low, high, ..] = value.to_le_bytes();
    num::Wrapping(u16::from_le_bytes([low, high]))
}

/// `point` less `by` on each axis, wrapping at 65,536.
fn less(point: RoomPoint, by: RoomPoint) -> RoomPoint {
    Pair {
        x: point.x - by.x,
        y: point.y - by.y,
    }
}

/// `point` plus `by` on each axis, wrapping at 65,536.
fn plus(point: RoomPoint, by: RoomPoint) -> RoomPoint {
    Pair {
        x: point.x + by.x,
        y: point.y + by.y,
    }
}

/// A room-pixel pair widened for the rotating view's arithmetic.
fn widened(point: RoomPoint) -> Pair<i64> {
    Pair {
        x: i64::from(point.x.0),
        y: i64::from(point.y.0),
    }
}

/// A screen position worked in wrapping room pixels, read as the signed result.
const fn on_screen(point: RoomPoint) -> Pair<i16> {
    Pair {
        x: point.x.0.cast_signed(),
        y: point.y.0.cast_signed(),
    }
}

impl BodyDrawing {
    /// Spec: `OrdinaryBodyPicture`. Her body as up to three draws in order: the upper map's
    /// pieces (`Wrapping`), the chest piece (`Lone`) and the lower map's pieces (`Wrapping`).
    /// A part the step doesn't have hands on no draw.
    ///
    /// Each map piece sits at the art origin plus its offset: the art origin is her centre on
    /// screen with the art displacement added to its vertical position, her centre on screen being
    /// the room centre less the layer origin, or in the rotating room the room point its view
    /// projects her centre to ([`ShaftView::project`]) less the layer origin. The chest piece sits
    /// at the unprojected room centre less the layer origin less its offset, left and up, even in
    /// the rotating room. Positions wrap at 65,536 and read as signed; each piece keeps its style.
    ///
    /// # Errors
    ///
    /// `MissingLook` where `content` has no picture for her figure or her step.
    pub fn picture(&self, content: &impl BodyContent) -> Result<Vec<BodyDraw>, MissingLook> {
        let picture = content
            .step_picture(&self.look)
            .ok_or(MissingLook(self.look))?;
        let centre = less(self.centre, self.layer_origin);
        let drawn_centre = self.rotating.map_or(centre, |rotating| {
            let projected = rotating
                .view
                .project(widened(self.centre), widened(rotating.pivot));
            let projected = Pair {
                x: room_pixels(projected.x),
                y: room_pixels(projected.y),
            };
            less(projected, self.layer_origin)
        });
        let art_origin = Pair {
            y: drawn_centre.y + room_pixels(i64::from(picture.displacement.0)),
            ..drawn_centre
        };
        let map = |pieces: &Vec<BodyPiece>| BodyDraw {
            placing: Placing::Wrapping,
            pieces: pieces
                .iter()
                .map(|piece| place_map_piece(*piece, art_origin))
                .collect(),
        };
        let chest = |chest: &ChestPiece| BodyDraw {
            placing: Placing::Lone,
            pieces: vec![place_chest(*chest, centre)],
        };
        Ok([
            picture.upper.as_ref().map(map),
            picture.chest.as_ref().map(chest),
            picture.lower.as_ref().map(map),
        ]
        .into_iter()
        .flatten()
        .collect())
    }
}

/// A map piece at `art_origin` plus its offset.
fn place_map_piece(piece: BodyPiece, art_origin: RoomPoint) -> ScreenPiece {
    let offset = Pair {
        x: room_pixels(i64::from(piece.position.x)),
        y: room_pixels(i64::from(piece.position.y)),
    };
    ScreenPiece {
        position: on_screen(plus(art_origin, offset)),
        style: piece.style,
    }
}

/// The chest piece at `centre`, her unprojected centre on screen, less its offset left and up. It
/// is always small.
fn place_chest(chest: ChestPiece, centre: RoomPoint) -> ScreenPiece {
    let offset = Pair {
        x: room_pixels(i64::from(chest.left)),
        y: room_pixels(i64::from(chest.up)),
    };
    ScreenPiece {
        position: on_screen(less(centre, offset)),
        style: ObjectStyle {
            tile: chest.tile,
            palette: chest.palette,
            size: ObjectSize::Small,
            priority: chest.priority,
            flips: chest.flips,
        },
    }
}
