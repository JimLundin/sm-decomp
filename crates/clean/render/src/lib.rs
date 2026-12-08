#![cfg(not(doctest))]

pub mod budget;
pub mod colour_effects;
pub mod light;
mod palette;
pub mod piece;
pub mod plane;
pub mod sprite;

pub use palette::{
    ActorOwner, ActorSet, Colour, ColourOwner, NoOwnerSet, OwnerSets, PALETTE_SLOTS, Palette,
    Palettes, ROW_COLOURS, RowColours, SEEN_COLOURS, SeenColours, SpriteSet, TileColours, TileSet,
};
