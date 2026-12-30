pub mod art;
pub(crate) mod checkpoint;
pub(crate) mod checkpoint_identity;
pub mod encode;
pub use encode::{light, plane, sprites};
pub(crate) mod enemy_tiles;
pub mod pad;
pub mod projectiles;
pub mod save_files;
pub(crate) mod vram_map;

pub(crate) fn copy_prefix<T: Copy>(slots: &mut [T], values: &[T]) {
    let source = values.get(..slots.len()).unwrap_or(values);
    if let Some(prefix) = slots.get_mut(..source.len()) {
        prefix.copy_from_slice(source);
    }
}
