use data::map::{
    AreaMap, AreaMaps, MAP_BIT_BYTES, MAP_PICTURE_COLUMNS, MAP_ROWS, MAPPED_AREAS, MapCells,
    PAGE_COLUMNS,
};

use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};

const MAP_TILEMAP_POINTERS: RomAddress = RomAddress::new(0x82, 0x964a);
const MAP_STATION_POINTERS: RomAddress = RomAddress::new(0x82, 0x9717);

const TILEMAP_POINTER_BYTES: usize = 3;
const STATION_POINTER_BYTES: usize = 2;
const TILEMAP_PAGES: usize = 3;

pub fn load(rom: Lorom<'_>) -> Result<AreaMaps, Refused> {
    let mut maps = Vec::with_capacity(MAPPED_AREAS.len());
    for (index, area) in MAPPED_AREAS.into_iter().enumerate() {
        let record = format!("{area:?} map tilemap");
        let read = Reader::new(rom, &record);
        let entry = read.advance(
            MAP_TILEMAP_POINTERS,
            index.strict_mul(TILEMAP_POINTER_BYTES),
        )?;
        let tilemap = crate::rom::address_from_long(read.array(entry)?);
        let page_columns = usize::from(PAGE_COLUMNS);
        let rows = usize::from(MAP_ROWS);
        let picture_columns = usize::from(MAP_PICTURE_COLUMNS);
        let page_words = page_columns.strict_mul(rows);
        let words = read.words(tilemap, page_words.strict_mul(TILEMAP_PAGES))?;
        let pictures = (0..rows)
            .flat_map(|row| (0..picture_columns).map(move |column| (column, row)))
            .map(|(column, row)| {
                let page = column.div_euclid(page_columns);
                let page_row = row.strict_mul(page_columns);
                let page_column = column.rem_euclid(page_columns);
                let offset = page
                    .strict_mul(page_words)
                    .strict_add(page_row)
                    .strict_add(page_column);
                words
                    .get(offset)
                    .and_then(|&word| crate::hud::look(word))
                    .ok_or_else(|| read.refused(Why::Layout))
            })
            .collect::<Result<Vec<data::assets::start::Look>, Refused>>()?;
        let bitmap_record = format!("{area:?} map station bitmap");
        let bitmap_reader = read.record(&bitmap_record);
        let pointer_entry = bitmap_reader.advance(
            MAP_STATION_POINTERS,
            index.strict_mul(STATION_POINTER_BYTES),
        )?;
        let bitmap = RomAddress::new(
            MAP_STATION_POINTERS.bank,
            bitmap_reader.word(pointer_entry)?,
        );
        let bytes: [u8; MAP_BIT_BYTES] = bitmap_reader.array(bitmap)?;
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
