//! Spec: `Dissolve`. The block size's range and its steps at either end.

use super::*;

/// `number` loaded as a block size from a saved byte.
fn load(number: u8) -> Option<BlockSize> {
    BlockSize::deserialize(
        serde::de::IntoDeserializer::<serde::de::value::Error>::into_deserializer(number),
    )
    .ok()
}

#[test]
fn a_block_size_is_0_to_15() {
    assert_eq!(BlockSize::SMALLEST.get(), 0);
    assert_eq!(BlockSize::LARGEST.get(), 15);
    assert_eq!(BlockSize::new(16), None);
    assert_eq!(load(15), Some(BlockSize::LARGEST));
    assert_eq!(load(16), None);
}

#[test]
fn a_block_size_grows_and_shrinks_stopping_at_either_end() {
    let seven = BlockSize::new(7).unwrap();
    assert_eq!(seven.grown().get(), 8);
    assert_eq!(seven.shrunk().get(), 6);
    assert_eq!(BlockSize::LARGEST.grown(), BlockSize::LARGEST);
    assert_eq!(BlockSize::SMALLEST.shrunk(), BlockSize::SMALLEST);
}
