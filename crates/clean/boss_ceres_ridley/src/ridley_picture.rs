//! Ridley's picture, piece by piece: which figure each piece of his picture shows, where each
//! piece of a figure appears on the screen, which pieces are left out at the screen's edges,
//! which palette each takes and the order of the draws. The sprite budget gives the pieces
//! their slots in this order, so the order decides which pieces vanish when the table fills.
//!
//! His picture comes in three groups, each made when the frame reaches it:
//! [`HisPicture::early_draws`] during his own turn, before Samus's picture;
//! [`HisPicture::body_draw`] after Samus's picture and her shots'; and
//! [`HisPicture::late_draws`] after every other actor's picture (`PictureOrder`).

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

/// `TailFigures`: the figures of the six places behind the tip, from the tip back to his body.
const LINKS: [LinkFigure; TAIL_SEGMENTS - 1] = [
    LinkFigure::Outer,
    LinkFigure::Outer,
    LinkFigure::Middle,
    LinkFigure::Middle,
    LinkFigure::Base,
    LinkFigure::Base,
];

/// `TopEdgeClip`: the picture's height, 224 lines.
const PICTURE_LINES: i16 = 224;

/// `BodyParts`: a part with either axis outside −128 to 383 px is left out.
const PARTS_WINDOW: core::ops::RangeInclusive<i16> = -128..=383;
/// `BodyParts`: a body piece with y from 0 to 255 is drawn there.
const BODY_LINES: core::ops::RangeInclusive<i16> = 0..=255;
/// `BodyParts`: a body piece is parked on line 240, below the picture.
const BODY_PARKED_LINE: i16 = 240;
/// `BodyParts`: his shake moves his body on a cycle of four runs.
const JITTER_RUNS: u16 = 4;
/// `BodyParts`: from the third run of the cycle on, his body moves left.
const LEFTWARD_FROM: u16 = 2;
/// `BodyParts`: his shake moves his body one pixel.
const JITTER: i16 = 1;
/// `BodyParts`: the most frames his own shake has left.
const MOST_SHAKE_FRAMES: u8 = 64;

/// `DoorWithHim`: the door's figure is placed on line `y mod 256`.
const DOOR_LINES: u16 = 256;
/// `DoorWithHim`: a door piece with y from −32 to 223 is drawn there.
const DOOR_SHOWN_LINES: core::ops::RangeInclusive<i16> = -32..=223;
/// `DoorWithHim`: a door piece it can't show is parked at x 384, line 224, out of sight.
const DOOR_PARKED: Pair<i16> = Pair { x: 384, y: 224 };
/// `DoorWithHim`: the station's shake moves the door on a cycle of four frames.
const DOOR_SHAKE_FRAMES: u16 = 4;
/// `DoorWithHim`: the frames left, mod 4, on which the door is 4 px to the left.
const FAR_SHIFT_FRAME: u16 = 2;
/// `DoorWithHim`: the frames left, mod 4, on which the door is 1 px to the left.
const NEAR_SHIFT_FRAME: u16 = 3;
/// `DoorWithHim`: the far shift.
const FAR_SHIFT: i16 = -4;
/// `DoorWithHim`: the near shift.
const NEAR_SHIFT: i16 = -1;

/// A piece of a draw: where it appears on the screen, its size and look as the content holds
/// them, and its palette. A parked piece is at its parked place: it takes its slot and shows
/// nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawnPiece<L> {
    /// Its place on the screen, px, signed.
    pub place: Pair<i16>,
    /// Its size.
    pub size: PieceSize,
    /// Its look.
    pub look: L,
    /// The palette it takes (`PartPalettes`).
    pub palette: PiecePalette,
}

/// One draw of his picture: a figure's pieces in the figure's order, with the draw's placing.
///
/// The sprite budget reads the placing with its count of pieces. A draw whose pieces are all
/// left out stays, with none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureDraw<L> {
    /// The figure it shows.
    pub figure: PictureFigure,
    /// How the sprite budget places it: `Capped` for the door, `Wrapping` for the rest.
    pub placing: Placing,
    /// Its pieces in order, the ones left out gone.
    pub pieces: Vec<DrawnPiece<L>>,
}

/// The door of his room, when it is the actor right after him, as a draw finds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorBeside {
    /// Its position in the room, px.
    pub position: Pair<Px>,
    /// Whether it is drawn with him (`DrawnWithRidley`): for the early draws before its turn
    /// this frame, for the late draws after it.
    pub drawn_with_him: bool,
}

/// What a group of his draws reads of the room when the frame reaches it.
///
/// For the early draws: the view before this frame's scroll, the door as its last turn left it and the shake as his
/// turn finds it. For the late draws: the view after the scroll, the door as its turn this frame
/// leaves it and the shake under way after the actors' turns, before the quake counts this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomAsDrawn {
    /// The room's camera, px.
    pub view: Pair<Px>,
    /// The actor right after him, when it is a door.
    pub door: Option<DoorBeside>,
    /// The station's shake's frames left, 0 to 65,535.
    pub shaking: u16,
}

/// The frames his own shake has left, 0 to 64 (the enemy framework's, which the quake starts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyShakeFrames(u8);

impl BodyShakeFrames {
    /// No shake left.
    pub const NONE: Self = Self(0);

    /// This many frames left, or none past 64.
    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames <= MOST_SHAKE_FRAMES {
            Some(Self(frames))
        } else {
            None
        }
    }

    /// How many frames are left.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// His own shake as the framework holds it when his body is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyShake {
    /// The frames it has left.
    pub frames_left: BodyShakeFrames,
    /// His run count: the framework's count of his turns.
    pub runs: u16,
}

/// What the body's draw answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyDraw<L> {
    /// The body's draw; none with no look.
    pub draw: Option<PictureDraw<L>>,
    /// His own shake's frames left after the draw, for the framework.
    pub frames_left: BodyShakeFrames,
}

/// Which palette a draw's pieces take.
#[derive(Clone, Copy)]
enum DrawPalette {
    /// Each piece its own content palette: the baby's.
    PiecesOwn,
    /// Every piece this one.
    All(PiecePalette),
}

impl DrawPalette {
    /// The palette a piece takes.
    const fn of<L>(self, piece: &ArtPiece<L>) -> PiecePalette {
        match self {
            Self::PiecesOwn => piece.palette,
            Self::All(palette) => palette,
        }
    }
}

/// What his turn leaves for his picture: his parts, the order of the baby and the door, his
/// look and the baby's (§12.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HisPicture {
    /// His tail and wings this run (`FightParts`); none outside his ordinary fight.
    pub parts: Option<FightParts>,
    /// The place of the baby and the door in the order (`FightPictureOrder`). The door's draw
    /// reads the actor after him, not the order's door.
    pub order: FightPictureOrder,
    /// His look at his position; none with no look.
    pub body: Option<Drawn<RidleyLook>>,
    /// The baby's look at its position; none with no look.
    pub baby: Option<Drawn<BabyLook>>,
}

impl HisPicture {
    /// Spec: `PictureOrder`. The early draws, made during his turn: his tail's seven places
    /// from the tip back to the base, then his wings; then, while the baby and the door come
    /// before the room layers, the baby's draw and the door's.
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

    /// Spec: `PictureOrder`, `BodyParts`. The body's draw, after Samus's picture and her
    /// shots', from the view after this frame's scroll.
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

    /// Spec: `PictureOrder`. The late draws, after every other picture of the room: while the
    /// baby and the door come after the room layers, the baby's draw and the door's.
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

    /// Spec: `PartPalettes`. His tail, wings and body share one palette: his own, or the hurt
    /// palette while his parts take the hurt colours. With no parts this run, his own.
    fn parts_palette(&self) -> PiecePalette {
        match self.parts.map(|parts| parts.colours) {
            Some(FightColours::Hurt) => PiecePalette::HURT,
            Some(FightColours::Normal) | None => PiecePalette::HIS,
        }
    }

    /// Spec: `TailFigures`, `PictureOrder`. A visible tail's seven draws, tip first, then the
    /// wings' draw; none for a part he doesn't show.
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

    /// Spec: `PictureOrder`. The baby's draw, if it is drawn, then the door's, if the actor
    /// after him is drawn with him.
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

/// `TopEdgeClip`, `BodyParts`: a figure drawn at room position `p` is placed on the screen at
/// `p − view` on each axis, 16-bit wrapping, read signed.
const fn on_screen(position: Pair<Px>, view: Pair<Px>) -> Pair<i16> {
    Pair {
        x: position.x.0.wrapping_sub(view.x.0).cast_signed(),
        y: position.y.0.wrapping_sub(view.y.0).cast_signed(),
    }
}

/// A piece placed at its figure's place plus its offsets, x and y.
fn offset_from<L>(place: Pair<i16>, piece: &ArtPiece<L>) -> Pair<i16> {
    Pair {
        x: place.x.wrapping_add(piece.x.offset()),
        y: place.y.wrapping_add(i16::from(piece.y)),
    }
}

/// Spec: `TopEdgeClip`. The tail's, the wings' and the baby's draws: each piece at the
/// figure's place plus its offsets; a piece with y under 0 or from 224 on is left out whole,
/// though its lower lines would show. Its x is never clipped.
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

/// A content piece drawn at a place in a palette.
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

/// Spec: `BodyParts`. His own shake with frames left moves the body's place one pixel left
/// when his run count mod 4 is 2 or 3, one pixel right when it is 0 or 1, and the draw spends
/// one of the frames left. With none left it stays.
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

/// Spec: `BodyParts`. His body, part by part: each part at the body's place plus its offset,
/// left out with all its pieces when either axis is outside −128 to 383; each piece of a kept
/// part at the part's place plus its offsets, then parked or drawn by its line.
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

/// Spec: `BodyParts`. A piece of a kept part. The quirk of the carry: when the part's x as a
/// 16-bit number plus the piece's stored x word reaches 65,536 or more, the piece is one line
/// lower. The quirk of the parking: a piece with y outside 0 to 255 keeps its slot, parked on
/// line 240 below the picture.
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

/// Spec: `DoorWithHim`. The door he draws stays where it is in the room: its figure is placed
/// at its x plus the shake's shift and on line `y mod 256`, whatever the view. Each piece at the
/// figure's place plus its offsets is drawn with y from −32 to 223; any other is parked out of
/// sight at x 384, line 224, keeping its slot. The draw is `Capped`, in the `Own` palette of
/// the door of his room (`PartPalettes`).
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

/// Spec: `DoorWithHim`. The door shakes sideways with the station: with the shake's frames
/// left `f`, 4 px left when `f mod 4` is 2, 1 px left when it is 3, and not at all when it is
/// 0 or 1, whatever the shake's layers or motion.
const fn door_shift(shaking: u16) -> i16 {
    match shaking % DOOR_SHAKE_FRAMES {
        FAR_SHIFT_FRAME => FAR_SHIFT,
        NEAR_SHIFT_FRAME => NEAR_SHIFT,
        _ => 0,
    }
}
