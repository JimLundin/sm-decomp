use crate::exact::sprites::HIDDEN_Y;
use actors::shaft::picture::FigureRequest;
use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};
use render::budget::{self, PictureRun, TooManyPieces};
use render::sprite;
use types::Pair;
use types::bounded::subtract_words;

pub type ScreenPoint = Pair<i32>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Placing {
    Mapped(SpriteSize),
    Lone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpritePiece {
    pub at: ScreenPoint,
    pub look: SpriteAttributes,
    pub placing: Placing,
}

impl SpritePiece {
    const fn is_lone(&self) -> bool {
        matches!(self.placing, Placing::Lone)
    }

    pub(crate) fn wrapping_piece(self) -> Option<sprite::SpritePiece> {
        let [x_low, x_high, ..] = self.at.x.to_le_bytes();
        let [y, ..] = self.at.y.to_le_bytes();
        let size = match self.placing {
            Placing::Mapped(size) => size,
            Placing::Lone => SpriteSize::Small,
        };
        SpritemapEntry {
            x: i16::from_le_bytes([x_low, x_high]),
            y,
            size,
            attributes: self.look,
        }
        .wrapping_piece()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpriteDraw {
    pub pieces: Vec<SpritePiece>,
}

impl SpriteDraw {
    pub(crate) fn runs(
        &self,
        placing: budget::Placing,
    ) -> Result<Vec<PictureRun<SpritePiece>>, TooManyPieces> {
        budget::picture_draws(placing, self.pieces.clone(), SpritePiece::is_lone)
    }

    pub fn place(&mut self, map: &Spritemap, origin: ScreenPoint) {
        self.place_pieces(
            map,
            PiecePlacement {
                origin,
                palette_bits: 0,
            },
            PieceRows::Mapped,
        );
    }

    pub(crate) fn place_pieces(
        &mut self,
        map: &Spritemap,
        PiecePlacement {
            origin,
            palette_bits,
        }: PiecePlacement,
        rows: PieceRows,
    ) {
        self.pieces.extend(map.entries.iter().map(
            |&SpritemapEntry {
                 x,
                 y,
                 size,
                 attributes,
             }| SpritePiece {
                at: Pair {
                    x: origin.x.wrapping_add(i32::from(x)),
                    y: rows.row(origin.y.wrapping_add(i32::from(y.cast_signed()))),
                },
                look: SpriteAttributes {
                    palette: attributes.palette | palette_bits,
                    ..attributes
                },
                placing: Placing::Mapped(size),
            },
        ));
    }

    pub fn lone(&mut self, at: ScreenPoint, look: SpriteAttributes) {
        self.pieces.push(SpritePiece {
            at,
            look,
            placing: Placing::Lone,
        });
    }
}

#[derive(Clone, Copy)]
pub(crate) enum PieceRows {
    Mapped,
    HiddenBurst,
}

impl PieceRows {
    fn row(self, row: i32) -> i32 {
        match self {
            Self::Mapped => row,
            Self::HiddenBurst => FigureRequest::burst_piece_row(row, HIDDEN_Y),
        }
    }
}

pub(crate) struct PiecePlacement {
    pub(crate) origin: ScreenPoint,
    pub(crate) palette_bits: u8,
}

#[must_use]
pub fn on_screen(at: u16, camera: u16) -> i32 {
    i32::from(subtract_words(at, camera).cast_signed())
}
