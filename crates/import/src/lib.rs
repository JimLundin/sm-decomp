//! The importers: the only code that knows the ROM's layout of the content it writes
//! (docs/architecture/assets.md §5). Each reads the player's ROM once and writes our own
//! formats, which `data` holds; `game` never depends on this crate.

pub mod actors;
mod address_map;
mod art;
pub mod audio;
pub mod blocks;
mod compression;
pub mod countdown;
pub mod discovery;
pub mod enemy;
pub mod explosion;
pub mod flashback;
pub mod flight;
pub mod frames;
pub mod hud;
pub mod intro;
pub mod landing_site;
mod level;
pub mod map;
pub mod palette;
pub mod playback;
mod plm;
pub mod projectile;
pub mod reader;
pub mod ridley_flyby;
pub mod ridley_picture;
pub mod ridley_ribs;
pub mod ridley_warning;
pub mod rom;
pub mod room;
pub mod room_effects;
pub mod samus;
pub mod save_files;
pub mod shaft;
pub mod slope;
pub mod spritemap;
pub mod start;
pub mod tileset;
pub mod world;
pub mod zebes;
