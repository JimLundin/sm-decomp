use crate::art::Depth;
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use data::assets::art::Tile;
use data::assets::ridley_ribs::{Art, STRIP_TILES};
const RIBS_TILE_BANK: u8 = 0xb0;
const RIBS_CLOSED: [u16; 2] = [0x9840, 0x9a40];
const RIBS_PARTLY_OPEN: [u16; 2] = [0xb800, 0xb900];
const RIBS_WIDE: [u16; 2] = [0xb840, 0xb940];

const TABLE: RomAddress = RomAddress::new(0xa6, 0xda71);

const ENTRY_BYTES: usize = 6;
const TABLE_BYTES: usize = 4 * ENTRY_BYTES + 2;

pub fn import(rom: Lorom<'_>) -> Result<Art, Refused> {
    let read = Reader::new(rom, "Ceres Ridley ribs cycle");
    let (entries, terminator) = read.bytes(TABLE, TABLE_BYTES)?.as_chunks::<ENTRY_BYTES>();
    let &[closed, opening, wide, closing] = entries else {
        return Err(read.refused(Why::Layout));
    };
    if terminator != TABLE.offset.to_le_bytes() || opening != closing {
        Err(read.refused(Why::Layout))
    } else {
        Ok(Art {
            closed: strips(read.record("Ceres Ridley ribs closed"), closed, RIBS_CLOSED)?,
            partly_open: strips(
                read.record("Ceres Ridley ribs partly open"),
                opening,
                RIBS_PARTLY_OPEN,
            )?,
            wide: strips(read.record("Ceres Ridley ribs wide"), wide, RIBS_WIDE)?,
        })
    }
}

fn strips(
    read: Reader<'_>,
    [wait_lo, wait_hi, top_lo, top_hi, bottom_lo, bottom_hi]: [u8; ENTRY_BYTES],
    observed_source: [u16; 2],
) -> Result<[[Tile; STRIP_TILES]; 2], Refused> {
    let top = u16::from_le_bytes([top_lo, top_hi]);
    let bottom = u16::from_le_bytes([bottom_lo, bottom_hi]);
    if u16::from_le_bytes([wait_lo, wait_hi]) != 20 || [top, bottom] != observed_source {
        Err(read.refused(Why::Layout))
    } else {
        Ok([strip(read, top)?, strip(read, bottom)?])
    }
}

fn strip(read: Reader<'_>, offset: u16) -> Result<[Tile; STRIP_TILES], Refused> {
    read.sheet(
        RomAddress::new(RIBS_TILE_BANK, offset),
        Depth::Four,
        STRIP_TILES,
    )?
    .as_slice()
    .try_into()
    .map_err(|_| read.refused(Why::Layout))
}

#[cfg(test)]
mod tests;
