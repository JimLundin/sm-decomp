use core::num;

use render::budget::Placing;
use types::{Pair, Px};

use crate::appearance::art::{
    ArtDisplacement, BodyObject, BodyPiece, ChestPiece, MountedFrame, ObjectSize, ObjectStyle,
};
use crate::appearance::clip::Step;
use crate::appearance::dust::RoomPoint;
use crate::appearance::elevator::ShaftView;
use crate::appearance::inputs::Figure;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BodyLook {
    pub figure: Figure,
    pub step: Step,
}

pub trait BodyContent {
    fn mounted_frame(&self, look: &BodyLook) -> Option<&MountedFrame>;
    fn half_height(&self, figure: &Figure) -> Option<u16>;
}

impl BodyLook {
    #[must_use]
    pub fn frame(self, content: &impl BodyContent) -> Option<&MountedFrame> {
        content.mounted_frame(&self)
    }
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

fn widened(
    Pair {
        x: num::Wrapping(x),
        y: num::Wrapping(y),
    }: RoomPoint,
) -> Pair<i64> {
    Pair {
        x: i64::from(x),
        y: i64::from(y),
    }
}

const fn on_screen(
    Pair {
        x: num::Wrapping(x),
        y: num::Wrapping(y),
    }: RoomPoint,
) -> Pair<i16> {
    Pair {
        x: x.cast_signed(),
        y: y.cast_signed(),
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
        let picture = self
            .look
            .frame(content)
            .and_then(|frame| frame.picture.as_ref())
            .ok_or(MissingLook(self.look))?;
        let centre = less(self.centre, self.layer_origin);
        let drawn_centre = less(self.projected_centre(), self.layer_origin);
        let ArtDisplacement(displacement) = picture.displacement;
        let art_origin = Pair {
            y: drawn_centre.y + room_pixels(i64::from(displacement)),
            ..drawn_centre
        };
        let map = |pieces: &Vec<BodyPiece>| BodyDraw {
            placing: Placing::Wrapping,
            pieces: pieces
                .iter()
                .map(|&piece| place_map_piece(piece, art_origin))
                .collect(),
        };
        let chest = |chest: &ChestPiece| BodyDraw {
            placing: Placing::Lone,
            pieces: Vec::from([place_chest(chest, centre)]),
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

fn place_chest(chest: &ChestPiece, centre: RoomPoint) -> ScreenPiece {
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
            flip: chest.flip,
        },
    }
}
