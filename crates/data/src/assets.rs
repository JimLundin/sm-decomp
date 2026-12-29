pub mod actors;
pub mod art;
pub mod audio;
mod content;
pub mod countdown;
pub mod discovery;
pub mod fingerprint;
pub mod flashback;
pub mod flight;
pub mod hud;
pub mod intro;
pub mod landing_site;
pub mod music;
pub mod playback;
pub mod projectile;
pub mod registry;
pub use registry::Registry;
pub mod ridley_flyby;
pub mod ridley_picture;
pub mod ridley_ribs;
pub mod ridley_warning;
pub mod room_effects;
pub mod samus;
pub mod shaft;
pub mod start;
pub mod tilesets;
pub mod world;

pub mod explosion;
pub mod zebes;

pub use content::{
    Ceres, Content, InvalidContent, Looks, RoomGraphics, Rooms, Scene, Scenes, Screens,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ContentRowError {
    #[error("sprite row outside palette")]
    RowOutsidePalette,
    #[error("invalid start place or name")]
    InvalidStart,
    #[error("Samus strip tile count")]
    StripTileCount,
    #[error("Samus strip pixel")]
    StripPixel,
    #[error("duplicate Samus pose art")]
    DuplicatePoseArt,
    #[error("duplicate unkeyed Samus pose")]
    DuplicateUnkeyedPose,
    #[error("duplicate Samus clip")]
    DuplicateClip,
}

fn positions<T, K: Eq + core::hash::Hash + Copy>(
    rows: &[T],
    key: impl Fn(&T) -> K,
) -> Result<std::collections::HashMap<K, usize>, K> {
    let repeat = rows
        .iter()
        .map(&key)
        .enumerate()
        .find(|&(seen, id)| rows.iter().take(seen).map(&key).any(|other| other == id));
    match repeat {
        Some((_, row_key)) => Err(row_key),
        None => Ok(rows
            .iter()
            .enumerate()
            .map(|(position, row)| (key(row), position))
            .collect()),
    }
}
