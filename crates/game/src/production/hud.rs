use data::assets::countdown::Figures;
use enum_map::EnumMap;
use interface_hud::{CountdownPicture, Draw, Figure, FigurePieces, HudState, Pieces, Place};
use types::Pair;

use crate::intent::SpriteDraw;
use data::assets::art::{Cell, PaletteRow, TileRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TilemapFault {
    MissingCell,
}

pub fn entries(state: &HudState) -> Result<Vec<Cell>, TilemapFault> {
    let mut entries = Vec::new();
    for y in 0_i32..3 {
        for x in 0_i32..32 {
            let tile = state
                .grid
                .get(Place { x, y })
                .ok_or(TilemapFault::MissingCell)?;
            entries.push(entry(tile));
        }
    }
    Ok(entries)
}

pub fn tilemap(state: &HudState) -> Result<Vec<u8>, TilemapFault> {
    Ok(entries(state)?
        .into_iter()
        .flat_map(|entry| crate::exact::art::cell_word(entry).to_le_bytes())
        .collect())
}

#[must_use]
pub const fn entry(tile: interface_hud::Tile) -> Cell {
    let flip = tile.look.flip;
    Cell {
        tile: TileRef(tile.look.picture.index()),
        palette: PaletteRow(tile.colours.number()),
        priority: true,
        flip_x: matches!(
            flip,
            interface_hud::Flip::Across | interface_hud::Flip::Both
        ),
        flip_y: matches!(flip, interface_hud::Flip::Down | interface_hud::Flip::Both),
    }
}

pub struct CountdownFigures<'a> {
    figures: &'a Figures,
    pieces: FigurePieces,
}

impl<'a> CountdownFigures<'a> {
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

    fn map(&self, figure: Figure) -> Option<&'a data::spritemap::Spritemap> {
        match figure {
            Figure::Time => Some(&self.figures.frame),
            Figure::Digit(digit) => self.figures.digits.get(usize::from(digit.value())),
        }
    }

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownFault {
    Pieces,
}
