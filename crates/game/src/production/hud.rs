//! The HUD's carried State and the encoding of its cells.

use canonical::model::Pinned;
use data::assets::countdown::Figures;
use enum_map::EnumMap;
use interface_hud::{CountdownPicture, Draw, Figure, FigurePieces, HudState, Pieces, Place};
use types::Pair;

use crate::intent::SpriteDraw;

/// The actual complete HUD drawing cannot supply an encoded cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TilemapFault {
    /// A cell within the complete HUD extent is absent.
    MissingCell,
}

/// Encode every actual HUD cell in native row order, including its flips and colour set.
/// HUD cells always have foreground priority in this output format.
///
/// # Errors
/// An absent cell rejects the complete output instead of filling or omitting it.
pub fn tilemap(state: &HudState) -> Result<Vec<u8>, TilemapFault> {
    let mut bytes = Vec::with_capacity(192);
    for y in 0_i32..3 {
        for x in 0_i32..32 {
            let tile = state
                .grid
                .get(Place { x, y })
                .ok_or(TilemapFault::MissingCell)?;
            bytes.extend_from_slice(&cell(tile));
        }
    }
    Ok(bytes)
}

/// Encode a HUD cell as the video hardware reads it.
#[must_use]
pub fn cell(tile: interface_hud::Tile) -> [u8; 2] {
    let flips = match tile.look.flip {
        interface_hud::Flip::None => 0,
        interface_hud::Flip::Across => 0x4000,
        interface_hud::Flip::Down => 0x8000,
        interface_hud::Flip::Both => 0xc000,
    };
    (tile.look.picture.index() | (u16::from(tile.colours.number()) << 10) | 0x2000 | flips)
        .to_le_bytes()
}

/// The countdown's figures as the importer supplies them, and their pieces, as the HUD's
/// `CountdownLayout` reads them.
pub struct CountdownFigures<'a> {
    figures: &'a Figures,
    pieces: FigurePieces,
}

impl<'a> CountdownFigures<'a> {
    /// The imported figures, with each figure's count of pieces.
    ///
    /// # Errors
    /// [`CountdownFault::Pieces`] when a figure holds more pieces than a draw can count.
    pub fn new(figures: &'a Figures) -> Result<Self, CountdownFault> {
        let count = |map: &data::spritemap::Spritemap| {
            u16::try_from(map.entries.len())
                .map(Pieces)
                .map_err(|_| CountdownFault::Pieces)
        };
        let digits = figures.digits.each_ref().map(count);
        if digits.iter().any(Result::is_err) {
            return Err(CountdownFault::Pieces);
        }
        Ok(Self {
            figures,
            pieces: FigurePieces {
                time: count(&figures.frame)?,
                digits: EnumMap::from_array(digits.map(|pieces| pieces.unwrap_or(Pieces(0)))),
            },
        })
    }

    /// The imported spritemap of `figure`.
    fn map(&self, figure: Figure) -> Option<&'a data::spritemap::Spritemap> {
        match figure {
            Figure::Time => Some(&self.figures.frame),
            Figure::Digit(digit) => self.figures.digits.get(usize::from(digit.value())),
        }
    }

    /// Spec: `CountdownLayout`, as the sprite encoder draws it: the model lays out `picture`, and
    /// each figure's imported pieces are placed around the figure's place, in the layout's
    /// colour set, as the layout's one draw. `None` for a picture with no figures.
    #[must_use]
    pub fn sprites(&self, picture: CountdownPicture) -> Option<(Draw, SpriteDraw)> {
        let layout = picture.layout(&self.pieces)?;
        let mut sprites = SpriteDraw::default();
        for placed in layout.figures {
            sprites.place(
                self.map(placed.figure)?,
                Pair {
                    x: i32::from(placed.at.x),
                    y: i32::from(placed.at.y),
                },
            );
        }
        for piece in &mut sprites.pieces {
            piece.look.palette = layout.colours.number();
        }
        Some((layout.draw, sprites))
    }
}

/// The imported countdown figures can't be counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownFault {
    /// A figure holds more pieces than a draw can count.
    Pieces,
}

/// The HUD's complete State, carried between whole frames of play.
pub struct HudPin;
impl Pinned for HudPin {
    type State = HudState;
    const NAME: &'static str = "production-frame-hud";
    const SHAPE: u64 = 0xE8F9_C0CF_E5D1_2326;
    // The escape countdown's place is a pair of 1/256ths of a pixel, x from 128 to 220 whole
    // pixels and y from 48 to 128: 128 whole pixels lies in both.
    const TRACE_U16_SAMPLES: &'static [(&'static str, u16)] = &[("Pair", 128 * 256)];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_shape_remains_pinned() {
        assert_eq!(canonical::model::pin_holds::<HudPin>(), Ok(()));
    }
}
