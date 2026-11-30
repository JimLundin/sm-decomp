use enum_map::{Enum, EnumMap};
use types::ceres_fight::WingBeat;
use types::{Pair, Side};

use crate::baby::BabyLook;
use crate::fight_picture::TailTipLook;
use crate::roar::RidleyLook;

const LAST_X_WORD: u16 = 511;
const FIRST_LEFTWARD_WORD: u16 = 256;
const X_WORDS: u16 = 512;
const LAST_PIECE_PALETTE: u8 = 7;

pub const TIP_LOOKS: usize = 16;
pub const WING_BEATS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceX(u16);

impl PieceX {
    #[must_use]
    pub const fn new(word: u16) -> Option<Self> {
        if word <= LAST_X_WORD {
            Some(Self(word))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn word(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn offset(self) -> i16 {
        if self.0 < FIRST_LEFTWARD_WORD {
            self.0.cast_signed()
        } else {
            self.0.wrapping_sub(X_WORDS).cast_signed()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceSize {
    Small,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PiecePalette(u8);

impl PiecePalette {
    pub const HURT: Self = Self(0);
    pub const HIS_DOOR: Self = Self(2);
    pub const HIS: Self = Self(7);

    #[must_use]
    pub const fn new(number: u8) -> Option<Self> {
        if number <= LAST_PIECE_PALETTE {
            Some(Self(number))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArtPiece<L> {
    pub x: PieceX,
    pub y: i8,
    pub size: PieceSize,
    pub look: L,
    pub palette: PiecePalette,
}

pub type ArtFigure<'a, L> = &'a [ArtPiece<L>];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyPart<'a, L> {
    pub offset: Pair<i16>,
    pub pieces: ArtFigure<'a, L>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum LinkFigure {
    Base,
    Middle,
    Outer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WingFigures<'a, L> {
    pub left: [ArtFigure<'a, L>; WING_BEATS],
    pub right: [ArtFigure<'a, L>; WING_BEATS],
}

#[derive(Clone, Copy, Debug)]
pub struct RidleyArt<'a, L> {
    pub tips: [ArtFigure<'a, L>; TIP_LOOKS],
    pub links: EnumMap<LinkFigure, ArtFigure<'a, L>>,
    pub wings: WingFigures<'a, L>,
    pub babies: EnumMap<BabyLook, ArtFigure<'a, L>>,
    pub door: ArtFigure<'a, L>,
    pub bodies: EnumMap<RidleyLook, &'a [BodyPart<'a, L>]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFigure {
    Tip(TailTipLook),
    Link(LinkFigure),
    Wings { facing: Side, beat: WingBeat },
    Baby(BabyLook),
    Door,
    Body(RidleyLook),
}

impl<'a, L> RidleyArt<'a, L> {
    #[must_use]
    pub fn pieces(&self, figure: PictureFigure) -> ArtFigure<'a, L> {
        match figure {
            PictureFigure::Tip(look) => self.tips.get(usize::from(look.get())),
            PictureFigure::Link(link) => Some(&self.links[link]),
            PictureFigure::Wings { facing, beat } => {
                let beats = match facing {
                    Side::Left => &self.wings.left,
                    Side::Right => &self.wings.right,
                };
                beats.get(usize::from(beat.get()))
            }
            PictureFigure::Baby(look) => Some(&self.babies[look]),
            PictureFigure::Door => Some(&self.door),
            PictureFigure::Body(_) => None,
        }
        .copied()
        .unwrap_or_default()
    }

    #[must_use]
    pub fn body(&self, look: RidleyLook) -> &'a [BodyPart<'a, L>] {
        self.bodies[look]
    }
}
