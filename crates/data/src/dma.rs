use crate::address::RomAddress;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BusAddress {
    pub bank: u8,
    pub offset: u16,
}

impl BusAddress {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DirectHdmaProgram {
    pub control: u8,
    pub destination: u8,
    pub source: BusAddress,
    pub terminal_cursor: u16,
}

pub type StandingStripSources =
    std::collections::BTreeMap<crate::assets::samus::body::StandingStripId, RomWords>;

pub const STANDARD_OBJECT_SOURCE: BusAddress = BusAddress {
    bank: 0x9a,
    offset: 0xd200,
};

// LEGACY: The cartridge queue compares the rib strip sources as well as the resulting pixels.
pub const RIBS_TILE_BANK: u8 = 0xb0;
pub const RIBS_CLOSED: [u16; 2] = [0x9840, 0x9a40];
pub const RIBS_PARTLY_OPEN: [u16; 2] = [0xb800, 0xb900];
pub const RIBS_WIDE: [u16; 2] = [0xb840, 0xb940];

pub const BEAM_TILE_SOURCE: BusAddress = BusAddress {
    bank: 0x9a,
    offset: 0xf200,
};

pub const SHAFT_OVERLAY_TILE_SOURCE: BusAddress = BusAddress {
    bank: 0xb0,
    offset: 0xc400,
};

pub const OAM_BUFFER: BusAddress = BusAddress {
    bank: 0x00,
    offset: 0x0370,
};

pub const PALETTE_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0xC000,
};

pub const HUD_TILEMAP_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0xC608,
};

pub const ENEMY_TILE_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0x7000,
};

pub const BG1_COLUMN_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0xC8C8,
};

pub const BG1_ROW_BUFFER: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0xC948,
};

pub const MESSAGE_BOX_SCROLL_TABLE: BusAddress = BusAddress {
    bank: 0x7E,
    offset: 0x3380,
};

pub const BG2_BUFFER_OFFSET: u16 = 0x0108;

#[cfg(test)]
mod tests;

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct GraphicsRef {
    pub bank: u8,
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

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Graphics {
    banks: Vec<(u8, Vec<u8>)>,
}

const ROM_HALF: u16 = 0x8000;

impl Graphics {
    #[must_use]
    pub const fn new(banks: Vec<(u8, Vec<u8>)>) -> Self {
        Self { banks }
    }

    #[must_use]
    pub fn bytes(&self, from: GraphicsRef, count: usize) -> Option<&[u8]> {
        let (_, bytes) = self.banks.iter().find(|(bank, _)| *bank == from.bank)?;
        let start = usize::from(from.offset.checked_sub(ROM_HALF)?);
        bytes.get(start..start.checked_add(count)?)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct RomWords {
    pub from: GraphicsRef,
    pub words: u16,
}
