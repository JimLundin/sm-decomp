use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};
use render::budget::{self, Draw, TooManyPieces};
use render::sprite;
use types::Pair;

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
    ) -> Result<Vec<(Draw, &[SpritePiece])>, TooManyPieces> {
        budget::picture_draws(placing, &self.pieces, |piece| {
            matches!(piece.placing, Placing::Lone)
        })
    }

    pub fn place(&mut self, map: &Spritemap, origin: ScreenPoint) {
        self.place_with_rows(map, origin, core::convert::identity);
    }

    pub(crate) fn place_with_rows(
        &mut self,
        map: &Spritemap,
        origin: ScreenPoint,
        row: impl Fn(i32) -> i32,
    ) {
        self.pieces
            .extend(map.entries.iter().map(|entry| SpritePiece {
                at: Pair {
                    x: origin.x.wrapping_add(i32::from(entry.x)),
                    y: row(origin.y.wrapping_add(i32::from(entry.y.cast_signed()))),
                },
                look: entry.attributes,
                placing: Placing::Mapped(entry.size),
            }));
    }

    pub fn lone(&mut self, at: ScreenPoint, look: SpriteAttributes) {
        self.pieces.push(SpritePiece {
            at,
            look,
            placing: Placing::Lone,
        });
    }
}

#[must_use]
pub fn on_screen(at: u16, camera: u16) -> i32 {
    i32::from(at.wrapping_sub(camera).cast_signed())
}
