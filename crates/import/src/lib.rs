pub mod actors;
mod address_map;
mod art;
pub mod audio;
pub mod blocks;
pub mod cache;
mod compression;
mod content;
pub mod countdown;
pub mod discovery;
pub mod dma;
pub mod enemy;
pub mod explosion;
mod figure;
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

pub use content::{ImportedContent, Places, content};

fn has_ordinal_keys<Key: Ord>(keys: &[Key]) -> bool {
    u16::try_from(keys.len()).is_ok()
        && keys
            .iter()
            .collect::<std::collections::BTreeSet<&Key>>()
            .len()
            == keys.len()
}
