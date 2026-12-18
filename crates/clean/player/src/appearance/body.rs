use core::num;

use render::budget::Placing;
use types::{Pair, Px};

use crate::appearance::clip::Step;
use crate::appearance::dust::RoomPoint;
use crate::appearance::elevator::{
    ArtDisplacement, BodyObject, BodyPiece, ObjectSize, ObjectStyle, ShaftView,
};
use crate::appearance::inputs::Figure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyLook {
    pub figure: Figure,
    pub step: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ChestPiece {
    pub left: i32,
    pub up: i32,
    pub tile: u16,
    pub palette: u8,
    pub priority: u8,
    pub flips: Pair<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct StepPicture {
    pub displacement: ArtDisplacement,
    pub upper: Option<Vec<BodyPiece>>,
    pub chest: Option<ChestPiece>,
    pub lower: Option<Vec<BodyPiece>>,
}

pub trait BodyContent {
    fn step_picture(&self, look: &BodyLook) -> Option<&StepPicture>;
    fn half_height(&self, figure: &Figure) -> Option<u16>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RotatingView {
    pub pivot: RoomPoint,
    pub view: ShaftView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyDrawing {
    pub look: BodyLook,
    pub centre: RoomPoint,
    pub layer_origin: RoomPoint,
    pub rotating: Option<RotatingView>,
}

pub type ScreenPiece = BodyObject<Pair<i16>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyDraw {
    pub placing: Placing,
    pub pieces: Vec<ScreenPiece>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingLook(pub BodyLook);

const fn room_pixels(value: i64) -> Px {
    let [low, high, ..] = value.to_le_bytes();
    num::Wrapping(u16::from_le_bytes([low, high]))
}

fn less(point: RoomPoint, by: RoomPoint) -> RoomPoint {
    Pair {
        x: point.x - by.x,
        y: point.y - by.y,
    }
}

fn plus(point: RoomPoint, by: RoomPoint) -> RoomPoint {
    Pair {
        x: point.x + by.x,
        y: point.y + by.y,
    }
}

fn widened(point: RoomPoint) -> Pair<i64> {
    Pair {
        x: i64::from(point.x.0),
        y: i64::from(point.y.0),
    }
}

const fn on_screen(point: RoomPoint) -> Pair<i16> {
    Pair {
        x: point.x.0.cast_signed(),
        y: point.y.0.cast_signed(),
    }
}

impl BodyDrawing {
    fn projected_centre(&self) -> RoomPoint {
        let Some(rotating) = self.rotating else {
            return self.centre;
        };
        let projected = rotating
            .view
            .project(widened(self.centre), widened(rotating.pivot));
        Pair {
            x: room_pixels(projected.x),
            y: room_pixels(projected.y),
        }
    }

    pub fn picture(&self, content: &impl BodyContent) -> Result<Vec<BodyDraw>, MissingLook> {
        let picture = content
            .step_picture(&self.look)
            .ok_or(MissingLook(self.look))?;
        let centre = less(self.centre, self.layer_origin);
        let drawn_centre = less(self.projected_centre(), self.layer_origin);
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
