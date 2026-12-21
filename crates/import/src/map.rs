use data::map::{
    AreaMap, AreaMaps, MAP_BIT_BYTES, MAP_PICTURE_COLUMNS, MAP_ROWS, MAPPED_AREAS, MapCells,
    PAGE_COLUMNS,
};

use crate::reader::{Reader, Refused, Why};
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
        let columns = usize::from(PAGE_COLUMNS);
        let rows = usize::from(MAP_ROWS);
        let page = columns.wrapping_mul(rows);
        let count = page.wrapping_mul(3);
        let words = read.words(tilemap, count)?;
        let pictures = (0..rows)
            .flat_map(|y| (0..usize::from(MAP_PICTURE_COLUMNS)).map(move |x| (x, y)))
            .map(|(x, y)| {
                let index = x
                    .div_euclid(columns)
                    .wrapping_mul(page)
                    .wrapping_add(y.wrapping_mul(columns))
                    .wrapping_add(x.rem_euclid(columns));
                words
                    .get(index)
                    .and_then(|&word| crate::hud::look(word))
                    .ok_or_else(|| read.refused(Why::Layout))
            })
            .collect::<Result<_, _>>()?;
        let record = format!("{area:?} map station bitmap");
        let read = read.record(&record);
        let entry = read.advance(MAP_STATION_POINTERS, index.wrapping_mul(2))?;
        let bitmap = RomAddress::new(MAP_STATION_POINTERS.bank, read.word(entry)?);
        let bytes: [u8; MAP_BIT_BYTES] = read.array(bitmap)?;
        maps.push(AreaMap {
            area,
            pictures,
            station: MapCells::from_bitmap(&bytes),
        });
    }
    AreaMaps::try_from(maps).map_err(|fault| Refused::new(&fault.to_string(), Why::Layout))
}

#[cfg(test)]
mod tests;
