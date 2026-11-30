//! Where the original's NMI DMAs read its work RAM buffers from.
//!
//! A DMA leaves its A-bus address in the channel's registers, past the bytes it read, and the
//! next frame's state holds those registers. The engine keeps its buffers as values, so these
//! are the one place their addresses in the original's memory are named.

use crate::address::RomAddress;
use serde::{Deserialize, Serialize};

/// An A-bus address: a bank and the offset in it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BusAddress {
    /// The bank.
    pub bank: u8,
    /// The offset in it.
    pub offset: u16,
}

impl BusAddress {
    /// The address `bytes` on, within the bank as a DMA's A-bus address stays.
    #[must_use]
    pub const fn advanced(self, bytes: u16) -> Self {
        Self {
            bank: self.bank,
            offset: self.offset.wrapping_add(bytes),
        }
    }
}

impl From<GraphicsRef> for BusAddress {
    fn from(GraphicsRef { bank, offset }: GraphicsRef) -> Self {
        Self { bank, offset }
    }
}

/// The posted registers and final table cursor of a direct scanline transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectHdmaProgram {
    /// The control byte selecting the transfer pattern.
    pub control: u8,
    /// The B-bus destination register.
    pub destination: u8,
    /// The table's first entry.
    pub source: BusAddress,
    /// The table cursor after its terminator was read.
    pub terminal_cursor: u16,
}

/// The OAM buffer, which the frame's DMA copies to OAM through channel 0.
pub const OAM_BUFFER: BusAddress = BusAddress {
    bank: 0x00,
    offset: 0x0370,
};

/// The palette buffer, which the frame's DMA copies to CGRAM through channel 1.
pub const PALETTE_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0xC000,
};

/// The HUD tilemap, rows 1 to 3, which the HUD update queues for the VRAM write table.
pub const HUD_TILEMAP_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0xC608,
};

/// Staging buffer for the starting room's enemy tiles.
pub const ENEMY_TILE_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0x7000,
};

/// BG1's block column buffer, the left 8x8 column then the right, which the column upload DMAs from.
pub const BG1_COLUMN_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0xC8C8,
};

/// BG1's block row buffer, the top 8x8 row then the bottom, which the row upload DMAs from.
pub const BG1_ROW_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0xC948,
};

/// The message box's BG3 Y scroll HDMA table, which HDMA channel 6 is pointed at.
pub const MESSAGE_BOX_SCROLL_TABLE: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0x3380,
};

/// How far BG2's column and row buffers lie after BG1's.
pub const BG2_BUFFER_OFFSET: u16 = 0x0108;

#[cfg(test)]
mod tests;

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// The OAM buffer, which `$80:933A` DMAs to OAM through channel 0.
// The palette buffer, which `$80:933A` DMAs to CGRAM through channel 1.
// The HUD tilemap, rows 1 to 3, which `$80:9CAD` queues for the VRAM write table.
// BG1's block column buffer, the left 8x8 column then the right, which `$80:8CD8` DMAs from
// (bank `$80` log, the column builder `$80:A9DE`).
// BG1's block row buffer, the top 8x8 row then the bottom, which `$80:8DAC` DMAs from (the
// row builder `$80:AB78`).
// the bottom row, which the draw (`$84:8DAA`) queues for the VRAM write table.
// The message box's BG3 Y scroll HDMA table, which `$85:8363` points HDMA channel 6 at.

/// Where in ROM an upload's graphics start: a reference [`Graphics`] resolves.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct GraphicsRef {
    /// The bank.
    pub bank: u8,
    /// The offset in it.
    pub offset: u16,
}

impl From<RomAddress> for GraphicsRef {
    fn from(address: RomAddress) -> Self {
        Self {
            bank: address.bank,
            offset: address.offset,
        }
    }
}

/// ROM graphics by bank: the ROM halves of the banks they were loaded from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Graphics {
    banks: Vec<(u8, Vec<u8>)>,
}

/// Where a bank's ROM half starts.
const ROM_HALF: u16 = 0x8000;

impl Graphics {
    /// Graphics by bank, with each bank starting at offset 0x8000.
    #[must_use]
    pub const fn new(banks: Vec<(u8, Vec<u8>)>) -> Self {
        Self { banks }
    }

    /// The `count` bytes at `from`, or `None` if they aren't all in one loaded bank's ROM
    /// half.
    #[must_use]
    pub fn bytes(&self, from: GraphicsRef, count: usize) -> Option<&[u8]> {
        let (_, bytes) = self.banks.iter().find(|(bank, _)| *bank == from.bank)?;
        let start = usize::from(from.offset.checked_sub(ROM_HALF)?);
        bytes.get(start..start.checked_add(count)?)
    }
}

/// Words of ROM graphics: where they start and how many.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct RomWords {
    /// The first word.
    pub from: GraphicsRef,
    /// How many.
    pub words: u16,
}
