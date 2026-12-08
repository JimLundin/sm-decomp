#![cfg(not(doctest))]

pub mod budget;
pub mod colour_effects;
pub mod light;
mod palette;
pub mod piece;
pub mod plane;
pub mod sprite;

pub use palette::{Colour, PALETTE_SLOTS, Palette, Palettes, ROW_COLOURS, RowColours};
