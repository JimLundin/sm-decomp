//! Reads the area maps and the cells revealed by each area's map station.

use data::map::{
    AreaMap, AreaMaps, BEYOND_WORDS, MAP_BIT_BYTES, MAP_TILEMAP_WORDS, MAPPED_AREAS, MapCells,
};

use crate::rom::{AddressError, Lorom, RomAddress};

/// The map tilemaps' long pointers, one per area.
const MAP_TILEMAP_POINTERS: RomAddress = RomAddress::new(0x82, 0x964a);
/// The map station bitmaps' pointers, one per area.
const MAP_STATION_POINTERS: RomAddress = RomAddress::new(0x82, 0x9717);

/// The maps of [`MAPPED_AREAS`] from the ROM.
///
/// # Errors
///
/// [`AddressError`] when a pointer table, a tilemap or a bitmap is outside the image.
pub fn load(rom: Lorom<'_>) -> Result<AreaMaps, AddressError> {
    let mut maps = Vec::with_capacity(MAPPED_AREAS.len());
    for (index, area) in (0_usize..).zip(MAPPED_AREAS) {
        let long = read_array::<3>(rom, MAP_TILEMAP_POINTERS, index.wrapping_mul(3))?;
        let tilemap = crate::rom::address_from_long(long);
        let read = MAP_TILEMAP_WORDS.wrapping_add(BEYOND_WORDS);
        let mut tiles: Vec<u16> = rom
            .read(tilemap, read.wrapping_mul(2))?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&word| u16::from_le_bytes(word))
            .collect();
        let beyond = tiles.split_off(MAP_TILEMAP_WORDS);
        let near = read_array::<2>(rom, MAP_STATION_POINTERS, index.wrapping_mul(2))?;
        let bitmap = RomAddress::new(MAP_STATION_POINTERS.bank, u16::from_le_bytes(near));
        let bytes: &[u8; MAP_BIT_BYTES] = rom
            .read(bitmap, MAP_BIT_BYTES)?
            .first_chunk()
            .ok_or(AddressError::PastEnd(bitmap))?;
        maps.push(AreaMap {
            area,
            tiles,
            beyond,
            station: MapCells::from_bitmap(bytes),
        });
    }
    Ok(AreaMaps(maps))
}

/// The `N` bytes `offset` bytes into the table at `table`.
fn read_array<const N: usize>(
    rom: Lorom<'_>,
    table: RomAddress,
    offset: usize,
) -> Result<[u8; N], AddressError> {
    let at = table.advance(offset).ok_or(AddressError::PastEnd(table))?;
    rom.read(at, N)?
        .first_chunk()
        .copied()
        .ok_or(AddressError::PastEnd(at))
}

#[cfg(test)]
mod tests;

// ROM sources for the data above, kept out of the public docs (the original's bank and
// RAM addresses, as the decoders use them):
// Bank $90 log, update mini-map `$90:A91B`, and its RAM map note on `$7E:07F7`: an area's
// The map tilemaps' long pointers, one per area (`$90:AA7C`: `$82:964A + [area] * 3`).
// The map station bitmaps' pointers into bank $82, one per area (`$90:A9C8`:
// `$82:9717 + [area] * 2`). The area maps are consecutive 1000h-byte blocks of bank $B5
// (Brinstar `$8000`, Crateria `$9000`, ...), so the words past one are the next block's.
