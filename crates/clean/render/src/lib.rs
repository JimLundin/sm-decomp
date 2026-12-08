#![cfg(not(doctest))]

pub mod budget;
pub mod colour_effects;
pub mod light;
mod palette;
pub mod piece;
pub mod plane;
pub mod sprite;

pub use palette::{
    BackgroundRow, Colour, ColourInRow, PALETTE_SLOTS, Palette, PaletteRow, Palettes, ROW_COLOURS,
    RowColours, SpriteRow,
};
