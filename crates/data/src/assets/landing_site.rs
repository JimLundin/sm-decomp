//! Standard graphics for the Landing Site receiving loader.

use crate::dma::BusAddress;

/// Transfer assets and their source identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graphics {
    /// Standard BG3 graphics, in the order of VRAM words.
    pub background: Vec<u16>,
    /// Increasing ROM portion of the standard sprite transfer.
    pub sprites: Vec<u8>,
    /// Source of the first sprite byte.
    pub sprite_source: BusAddress,
    /// Length of the full sprite transfer, including the later mapped-RAM portion.
    pub sprite_length: u16,
    /// The tiles the loader fills its prepared maps with, by tile number.
    pub fills: Fills,
}

/// The fill tiles of the two prepared maps, by tile number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fills {
    /// The tile of the first map's top band.
    pub top_band: u16,
    /// The blank tile of the first map.
    pub first_blank: u16,
    /// The blank tile of the second map.
    pub second_blank: u16,
}
