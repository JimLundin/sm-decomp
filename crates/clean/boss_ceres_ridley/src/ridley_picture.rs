use types::sprite_budget::Placing;
use types::{Pair, Px};

use crate::baby::BabyLook;
use crate::fight_picture::{FightColours, FightParts, FightPictureOrder, RoomLayerOrder};
use crate::flight_tail::TAIL_SEGMENTS;
use crate::ridley::Drawn;
use crate::ridley_art::{
    ArtFigure, ArtPiece, LinkFigure, PictureFigure, PiecePalette, PieceSize, RidleyArt,
};
use crate::roar::RidleyLook;

const LINKS: [LinkFigure; TAIL_SEGMENTS - 1] = [
    LinkFigure::Outer,
    LinkFigure::Outer,
    LinkFigure::Middle,
    LinkFigure::Middle,
    LinkFigure::Base,
    LinkFigure::Base,
];

const PICTURE_LINES: i16 = 224;

const PARTS_WINDOW: core::ops::RangeInclusive<i16> = -128..=383;
const BODY_LINES: core::ops::RangeInclusive<i16> = 0..=255;
const BODY_PARKED_LINE: i16 = 240;
const JITTER_RUNS: u16 = 4;
const LEFTWARD_FROM: u16 = 2;
const JITTER: i16 = 1;
const MOST_SHAKE_FRAMES: u8 = 64;

const DOOR_LINES: u16 = 256;
const DOOR_SHOWN_LINES: core::ops::RangeInclusive<i16> = -32..=223;
const DOOR_PARKED: Pair<i16> = Pair { x: 384, y: 224 };
const DOOR_SHAKE_FRAMES: u16 = 4;
const FAR_SHIFT_FRAME: u16 = 2;
const NEAR_SHIFT_FRAME: u16 = 3;
const FAR_SHIFT: i16 = -4;
const NEAR_SHIFT: i16 = -1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawnPiece<L> {
    pub place: Pair<i16>,
    pub size: PieceSize,
    pub look: L,
    pub palette: PiecePalette,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureDraw<L> {
    pub figure: PictureFigure,
    pub placing: Placing,
    pub pieces: Vec<DrawnPiece<L>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorBeside {
    pub position: Pair<Px>,
    pub drawn_with_him: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomAsDrawn {
    pub view: Pair<Px>,
    pub door: Option<DoorBeside>,
    pub shaking: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyShakeFrames(u8);

impl BodyShakeFrames {
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames <= MOST_SHAKE_FRAMES {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyShake {
    pub frames_left: BodyShakeFrames,
    pub runs: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyDraw<L> {
    pub draw: Option<PictureDraw<L>>,
    pub frames_left: BodyShakeFrames,
}

#[derive(Clone, Copy)]
enum DrawPalette {
    PiecesOwn,
    All(PiecePalette),
}

impl DrawPalette {
    const fn of<L>(self, piece: &ArtPiece<L>) -> PiecePalette {
        match self {
            Self::PiecesOwn => piece.palette,
            Self::All(palette) => palette,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HisPicture {
    pub parts: Option<FightParts>,
    pub order: FightPictureOrder,
    pub body: Option<Drawn<RidleyLook>>,
    pub baby: Option<Drawn<BabyLook>>,
}

impl HisPicture {
    #[must_use]
    pub fn early_draws<L: Copy>(
        &self,
        art: &RidleyArt<'_, L>,
        room: RoomAsDrawn,
    ) -> Vec<PictureDraw<L>> {
        let mut draws = self.tail_and_wings(art, room.view);
        if self.order.opportunity == RoomLayerOrder::Before {
            draws.extend(self.baby_and_door(art, room));
        }
        draws
    }

    #[must_use]
    pub fn body_draw<L: Copy>(
        &self,
        art: &RidleyArt<'_, L>,
        view: Pair<Px>,
        shake: BodyShake,
    ) -> BodyDraw<L> {
        let Some(body) = self.body else {
            return BodyDraw {
                draw: None,
                frames_left: shake.frames_left,
            };
        };
        let (place, frames_left) = shaken(on_screen(body.position, view), shake);
        BodyDraw {
            draw: Some(PictureDraw {
                figure: PictureFigure::Body(body.look),
                placing: Placing::Wrapping,
                pieces: body_pieces(art, body.look, place, self.parts_palette()),
            }),
            frames_left,
        }
    }

    #[must_use]
    pub fn late_draws<L: Copy>(
        &self,
        art: &RidleyArt<'_, L>,
        room: RoomAsDrawn,
    ) -> Vec<PictureDraw<L>> {
        if self.order.opportunity == RoomLayerOrder::After {
            self.baby_and_door(art, room)
        } else {
            Vec::new()
        }
    }

    fn parts_palette(&self) -> PiecePalette {
        match self.parts.map(|parts| parts.colours) {
            Some(FightColours::Hurt) => PiecePalette::HURT,
            Some(FightColours::Normal) | None => PiecePalette::HIS,
        }
    }

    fn tail_and_wings<L: Copy>(
        &self,
        art: &RidleyArt<'_, L>,
        view: Pair<Px>,
    ) -> Vec<PictureDraw<L>> {
        let Some(parts) = self.parts else {
            return Vec::new();
        };
        let palette = DrawPalette::All(self.parts_palette());
        let tail = parts.tail.into_iter().flat_map(|tail| {
            core::iter::once(PictureFigure::Tip(tail.tip))
                .chain(LINKS.map(PictureFigure::Link))
                .zip(tail.anchors)
        });
        let wings = parts.wing.map(|wing| {
            let figure = PictureFigure::Wings {
                facing: wing.facing,
                beat: wing.beat,
            };
            (figure, wing.anchor)
        });
        tail.chain(wings)
            .map(|(figure, place)| {
                clipped(figure, art.pieces(figure), on_screen(place, view), palette)
            })
            .collect()
    }

    fn baby_and_door<L: Copy>(
        &self,
        art: &RidleyArt<'_, L>,
        room: RoomAsDrawn,
    ) -> Vec<PictureDraw<L>> {
        let baby = self.baby.filter(|_| self.order.baby).map(|baby| {
            let figure = PictureFigure::Baby(baby.look);
            let place = on_screen(baby.position, room.view);
            clipped(figure, art.pieces(figure), place, DrawPalette::PiecesOwn)
        });
        let door = room
            .door
            .filter(|door| door.drawn_with_him)
            .map(|door| door_draw(art.door, door.position, room.shaking));
        baby.into_iter().chain(door).collect()
    }
}

const fn on_screen(position: Pair<Px>, view: Pair<Px>) -> Pair<i16> {
    Pair {
        x: position.x.0.wrapping_sub(view.x.0).cast_signed(),
        y: position.y.0.wrapping_sub(view.y.0).cast_signed(),
    }
}

fn offset_from<L>(place: Pair<i16>, piece: &ArtPiece<L>) -> Pair<i16> {
    Pair {
        x: place.x.wrapping_add(piece.x.offset()),
        y: place.y.wrapping_add(i16::from(piece.y)),
    }
}

fn clipped<L: Copy>(
    figure: PictureFigure,
    pieces: ArtFigure<'_, L>,
    place: Pair<i16>,
    palette: DrawPalette,
) -> PictureDraw<L> {
    PictureDraw {
        figure,
        placing: Placing::Wrapping,
        pieces: pieces
            .iter()
            .map(|piece| (offset_from(place, piece), piece))
            .filter(|(at, _)| (0..PICTURE_LINES).contains(&at.y))
            .map(|(at, piece)| drawn(at, piece, palette.of(piece)))
            .collect(),
    }
}

const fn drawn<L: Copy>(
    place: Pair<i16>,
    piece: &ArtPiece<L>,
    palette: PiecePalette,
) -> DrawnPiece<L> {
    DrawnPiece {
        place,
        size: piece.size,
        look: piece.look,
        palette,
    }
}

const fn shaken(place: Pair<i16>, shake: BodyShake) -> (Pair<i16>, BodyShakeFrames) {
    let Some(left) = shake.frames_left.0.checked_sub(1) else {
        return (place, shake.frames_left);
    };
    let jitter = if shake.runs % JITTER_RUNS >= LEFTWARD_FROM {
        -JITTER
    } else {
        JITTER
    };
    let moved = Pair {
        x: place.x.wrapping_add(jitter),
        y: place.y,
    };
    (moved, BodyShakeFrames(left))
}

fn body_pieces<L: Copy>(
    art: &RidleyArt<'_, L>,
    look: RidleyLook,
    place: Pair<i16>,
    palette: PiecePalette,
) -> Vec<DrawnPiece<L>> {
    art.body(look)
        .iter()
        .map(|part| {
            let at = Pair {
                x: place.x.wrapping_add(part.offset.x),
                y: place.y.wrapping_add(part.offset.y),
            };
            (at, part.pieces)
        })
        .filter(|(at, _)| PARTS_WINDOW.contains(&at.x) && PARTS_WINDOW.contains(&at.y))
        .flat_map(|(at, pieces)| {
            pieces
                .iter()
                .map(move |piece| body_piece(at, piece, palette))
        })
        .collect()
}

fn body_piece<L: Copy>(
    part: Pair<i16>,
    piece: &ArtPiece<L>,
    palette: PiecePalette,
) -> DrawnPiece<L> {
    let carried = part.x.cast_unsigned().checked_add(piece.x.word()).is_none();
    let mut at = offset_from(part, piece);
    if carried {
        at.y = at.y.wrapping_add(1);
    }
    if !BODY_LINES.contains(&at.y) {
        at.y = BODY_PARKED_LINE;
    }
    drawn(at, piece, palette)
}

fn door_draw<L: Copy>(door: ArtFigure<'_, L>, position: Pair<Px>, shaking: u16) -> PictureDraw<L> {
    let place = Pair {
        x: position.x.0.cast_signed().wrapping_add(door_shift(shaking)),
        y: (position.y.0 % DOOR_LINES).cast_signed(),
    };
    PictureDraw {
        figure: PictureFigure::Door,
        placing: Placing::Capped,
        pieces: door
            .iter()
            .map(|piece| {
                let at = offset_from(place, piece);
                let at = if DOOR_SHOWN_LINES.contains(&at.y) {
                    at
                } else {
                    DOOR_PARKED
                };
                drawn(at, piece, PiecePalette::HIS_DOOR)
            })
            .collect(),
    }
}

const fn door_shift(shaking: u16) -> i16 {
    match shaking % DOOR_SHAKE_FRAMES {
        FAR_SHIFT_FRAME => FAR_SHIFT,
        NEAR_SHIFT_FRAME => NEAR_SHIFT,
        _ => 0,
    }
}
