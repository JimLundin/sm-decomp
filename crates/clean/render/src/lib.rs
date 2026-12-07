#![cfg(not(doctest))]

pub mod colour_effects;
mod palette;
pub mod plane;
pub mod sprite_budget;

pub use palette::{Colour, PALETTE_SLOTS, Palette, Palettes, ROW_COLOURS, RowColours};
