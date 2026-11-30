use data::map::{
    AreaMap, AreaMaps, BEYOND_WORDS, MAP_BIT_BYTES, MAP_TILEMAP_WORDS, MAPPED_AREAS, MapCells,
};

use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};

const MAP_TILEMAP_POINTERS: RomAddress = RomAddress::new(0x82, 0x964a);
const MAP_STATION_POINTERS: RomAddress = RomAddress::new(0x82, 0x9717);

pub fn load(rom: Lorom<'_>) -> Result<AreaMaps, Refused> {
    let mut maps = Vec::with_capacity(MAPPED_AREAS.len());
    for (index, area) in (0_usize..).zip(MAPPED_AREAS) {
        let record = format!("{area:?} map tilemap");
        let read = Reader::new(rom, &record);
        let entry = read.advance(MAP_TILEMAP_POINTERS, index.wrapping_mul(3))?;
        let tilemap = crate::rom::address_from_long(read.array(entry)?);
        let count = MAP_TILEMAP_WORDS.wrapping_add(BEYOND_WORDS);
        let mut tiles = read.words(tilemap, count)?;
        let beyond = tiles.split_off(MAP_TILEMAP_WORDS);
        let record = format!("{area:?} map station bitmap");
        let read = read.record(&record);
        let entry = read.advance(MAP_STATION_POINTERS, index.wrapping_mul(2))?;
        let bitmap = RomAddress::new(MAP_STATION_POINTERS.bank, read.word(entry)?);
        let bytes: [u8; MAP_BIT_BYTES] = read.array(bitmap)?;
        maps.push(AreaMap {
            area,
            tiles,
            beyond,
            station: MapCells::from_bitmap(&bytes),
        });
    }
    Ok(AreaMaps(maps))
}

#[cfg(test)]
mod tests;
