use data::assets::countdown::Figures;
use enum_map::EnumMap;
use hud::{CountdownArt, HudState, Place};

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

pub fn countdown_art(figures: &Figures) -> Result<CountdownArt, CountdownFault> {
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
    let display_digits = digits.try_into().map_err(|_| CountdownFault::Pieces)?;
    Ok(CountdownArt {
        time,
        digits: EnumMap::from_array(display_digits),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownFault {
    Pieces,
}
