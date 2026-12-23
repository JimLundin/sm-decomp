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

fn positions<T, K: Eq + core::hash::Hash + Copy>(
    rows: &[T],
    key: impl Fn(&T) -> K,
) -> Result<std::collections::HashMap<K, usize>, K> {
    let mut index = std::collections::HashMap::with_capacity(rows.len());
    for (position, row) in rows.iter().enumerate() {
        let row_key = key(row);
        let std::collections::hash_map::Entry::Vacant(slot) = index.entry(row_key) else {
            return Err(row_key);
        };
        let _ = slot.insert(position);
    }
    Ok(index)
}
