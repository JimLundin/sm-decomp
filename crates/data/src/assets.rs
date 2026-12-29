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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFault {
    RowOutsidePalette,
    InvalidStart,
    StripTileCount,
    StripPixel,
    DuplicatePoseArt,
    DuplicateUnkeyedPose,
    DuplicateClip,
}

impl core::fmt::Display for RowFault {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::RowOutsidePalette => "sprite row outside palette",
            Self::InvalidStart => "invalid start place or name",
            Self::StripTileCount => "Samus strip tile count",
            Self::StripPixel => "Samus strip pixel",
            Self::DuplicatePoseArt => "duplicate Samus pose art",
            Self::DuplicateUnkeyedPose => "duplicate unkeyed Samus pose",
            Self::DuplicateClip => "duplicate Samus clip",
        })
    }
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
