use data::assets::countdown::Figures;
use enum_map::EnumMap;
use hud::{CountdownArt, Grid, HudState, Place};

use data::assets::art::{BackgroundPriority, Cell, PaletteRow};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TilemapFault {
    MissingCell,
}

const HUD_OVERLAY_COLUMNS: usize = 32;
const HUD_OVERLAY_ROWS: usize = 3;

pub fn entries(state: &HudState) -> Result<Vec<Cell>, TilemapFault> {
    let grid: &Grid<hud::Tile, HUD_OVERLAY_COLUMNS, HUD_OVERLAY_ROWS> = &state.grid;
    let row = |y| {
        (0_i32..)
            .take(HUD_OVERLAY_COLUMNS)
            .map(move |x| Place { x, y })
    };
    (0_i32..)
        .take(HUD_OVERLAY_ROWS)
        .flat_map(row)
        .map(|place| grid.get(place).map(entry).ok_or(TilemapFault::MissingCell))
        .collect()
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
    let digits =
        EnumMap::<hud::Digit, &data::spritemap::Spritemap>::from_array(figures.digits.each_ref())
            .try_map(digit_figure)?;
    Ok(CountdownArt { time, digits })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownFault {
    Pieces,
}

fn digit_figure(
    _: hud::Digit,
    digit: &data::spritemap::Spritemap,
) -> Result<render::sprite::SpriteFigure, CountdownFault> {
    digit.wrapping_figure().ok_or(CountdownFault::Pieces)
}
