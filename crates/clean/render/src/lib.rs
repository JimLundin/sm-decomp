#![cfg(not(doctest))]

pub mod colour_effects;
pub mod light;
mod palette;
pub mod piece;
pub mod plane;
pub mod sprite_budget;

pub use palette::{Colour, PALETTE_SLOTS, Palette, Palettes, ROW_COLOURS, RowColours};
