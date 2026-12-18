use data::assets::countdown::Figures;
use enum_map::EnumMap;
use hud::{CountdownArt, CountdownPicture, Draw, Figure, FigurePieces, HudState, Pieces, Place};
use types::Pair;

use crate::intent::SpriteDraw;
use data::assets::art::{BackgroundPriority, Cell, PaletteRow};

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

#[must_use]
pub const fn entry(tile: hud::Tile) -> Cell {
    Cell::from_look(
        tile.look,
        PaletteRow(tile.colours.number()),
        BackgroundPriority::Front,
    )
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

pub(crate) fn countdown_art(figures: &Figures) -> Result<CountdownArt, CountdownFault> {
    let time = figures
        .frame
        .wrapping_figure()
        .ok_or(CountdownFault::Pieces)?;
    let digits: Vec<_> = figures
        .digits
        .iter()
        .map(data::spritemap::Spritemap::wrapping_figure)
        .collect::<Option<_>>()
        .ok_or(CountdownFault::Pieces)?;
    let digits = digits.try_into().map_err(|_| CountdownFault::Pieces)?;
    Ok(CountdownArt {
        time,
        digits: EnumMap::from_array(digits),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownFault {
    Pieces,
}
