//! Read the object strips for Ridley's ordinary ribs animation.

use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::ridley_ribs::{Art, STRIP_WORDS, Strip, Strips};
use data::dma::BusAddress;

const TABLE: Place = Place::new(0xa6, 0xda71);
const TILE_BANK: u8 = 0xb0;
const ENTRY_BYTES: usize = 6;
const TABLE_BYTES: usize = 4 * ENTRY_BYTES + 2;
const STRIP_BYTES: usize = 2 * STRIP_WORDS;

/// Read all three ribs looks and validate the reference cycle.
///
/// # Errors
/// A missing or malformed cycle, or unreadable strip, returns its fault.
pub fn import(rom: Lorom<'_>) -> Result<Art, Refused> {
    let read = Reader::new(rom, "Ceres Ridley ribs cycle");
    let (entries, terminator) = read.bytes(TABLE, TABLE_BYTES)?.as_chunks::<ENTRY_BYTES>();
    let [closed, opening, wide, closing] = entries else {
        return Err(read.refused(Why::Layout));
    };
    if terminator != TABLE.offset.to_le_bytes() || opening != closing {
        return Err(read.refused(Why::Layout));
    }
    Ok(Art {
        closed: strips(read.record("Ceres Ridley ribs closed"), *closed)?,
        partly_open: strips(read.record("Ceres Ridley ribs partly open"), *opening)?,
        wide: strips(read.record("Ceres Ridley ribs wide"), *wide)?,
    })
}

fn strips(
    read: Reader<'_>,
    [wait_lo, wait_hi, top_lo, top_hi, bottom_lo, bottom_hi]: [u8; ENTRY_BYTES],
) -> Result<Strips, Refused> {
    if u16::from_le_bytes([wait_lo, wait_hi]) != 20 {
        return Err(read.refused(Why::Layout));
    }
    Ok([
        strip(read, u16::from_le_bytes([top_lo, top_hi]))?,
        strip(read, u16::from_le_bytes([bottom_lo, bottom_hi]))?,
    ])
}

fn strip(read: Reader<'_>, offset: u16) -> Result<Strip, Refused> {
    let at = Place::new(TILE_BANK, offset);
    let words: &[[u8; 2]; STRIP_WORDS] = read
        .bytes(at, STRIP_BYTES)?
        .as_chunks::<2>()
        .0
        .try_into()
        .map_err(|_| read.refused(Why::Outside))?;
    Ok(Strip {
        source: BusAddress {
            bank: TILE_BANK,
            offset,
        },
        words: words.map(u16::from_le_bytes),
    })
}
