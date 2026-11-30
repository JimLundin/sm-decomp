//! Decode decompressed level and scroll table bytes.

use crate::rom::{AddressError, Lorom, RomAddress};
use data::level::{Block, Layer2Block, SCROLL_TABLE_BYTES, ScrollArea};
use data::room::Screens;

/// A room's decoded level data.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Level {
    /// Layer 1, row-major from the top left.
    pub layer1: Vec<Block>,
    /// Layer 2, when the level data has one; otherwise the room draws its library background.
    pub layer2: Option<Vec<Layer2Block>>,
}

/// Why level data doesn't decode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelError {
    /// Shorter than the size word.
    NoSize,
    /// Layer 1's size is odd: not a word a block.
    OddSize(u16),
    /// The length is neither layer 1 and the BTS nor those and layer 2.
    Length {
        /// Blocks, from the size word.
        blocks: usize,
        /// The data's length.
        len: usize,
    },
}

/// The level in `bytes`, decompressed level data; the length says whether layer 2 is
/// there: 2 + 3n bytes without it, 2 + 5n with it, n the blocks the size word gives.
///
/// # Errors
///
/// [`LevelError`] when the size word is missing or odd, or the length fits neither.
pub fn decode(bytes: &[u8]) -> Result<Level, LevelError> {
    let (size, rest) = bytes.split_first_chunk::<2>().ok_or(LevelError::NoSize)?;
    let size = u16::from_le_bytes(*size);
    if size & 1 != 0 {
        return Err(LevelError::OddSize(size));
    }
    let blocks = usize::from(size >> 1);
    let length = LevelError::Length {
        blocks,
        len: bytes.len(),
    };
    let (layer1, rest) = rest.split_at_checked(usize::from(size)).ok_or(length)?;
    let (bts, layer2) = rest.split_at_checked(blocks).ok_or(length)?;
    let words = |data: &[u8]| -> Vec<u16> {
        data.as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect()
    };
    let layer2 = match layer2.len() {
        0 => None,
        len if len == usize::from(size) => Some(
            words(layer2)
                .into_iter()
                .map(Layer2Block::from_word)
                .collect(),
        ),
        _ => return Err(length),
    };
    let layer1 = words(layer1)
        .into_iter()
        .zip(bts)
        .map(|(word, &bts)| Block::new(word, bts))
        .collect();
    Ok(Level { layer1, layer2 })
}

/// Whether a state's scroll pointer names a table, rather than preset scrolls.
#[must_use]
const fn names_scroll_table(pointer: RomAddress) -> bool {
    pointer.offset & 0x8000 != 0
}

/// The scroll areas a state's scroll pointer gives a room of `size`, a screen each,
/// row-major.
///
/// A pointer of 0x8000 or more names a table: its [`SCROLL_TABLE_BYTES`] bytes are the room's
/// screens and then the run after them, which a read below the room's last row takes. One
/// below 0x8000 has no table: the room's screens are every one green but the bottom row, which
/// is the pointer's low byte plus one, and nothing after them.
///
/// # Errors
///
/// [`AddressError`] when the table is outside the image.
pub fn scroll_areas(
    rom: Lorom<'_>,
    pointer: RomAddress,
    size: Screens,
) -> Result<Vec<ScrollArea>, AddressError> {
    let width = usize::from(size.width);
    let screens = width.wrapping_mul(usize::from(size.height));
    if !names_scroll_table(pointer) {
        let [low, _] = pointer.offset.to_le_bytes();
        let bottom = ScrollArea::from(low.wrapping_add(1));
        let top = screens.saturating_sub(width);
        return Ok((0..screens)
            .map(|screen| {
                if screen < top {
                    ScrollArea::Green
                } else {
                    bottom
                }
            })
            .collect());
    }
    Ok(rom
        .read(pointer, SCROLL_TABLE_BYTES)?
        .iter()
        .copied()
        .map(ScrollArea::from)
        .collect())
}

#[cfg(test)]
mod tests;
