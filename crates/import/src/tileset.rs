use crate::art::{Depth, cell, sheet, words};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::{BlockLook, Cell, PaletteSet, ROW_COLOURS};
use data::assets::tilesets::{BlockSource, SharedElements, TILESETS, Tileset, Tilesets};
use data::assets::world::World;
use data::room::Area;
use rooms::loader::TilesetId;

use crate::world::tileset_index;

const TILESET_POINTERS: RomAddress = RomAddress::new(0x8f, 0xe7a7);
const CRE_TILE_TABLE: RomAddress = RomAddress::new(0xb9, 0xa09d);
const ENTRY_BYTES: usize = 8;
const ROW_BYTES: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TilesetIndex(pub u8);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raw {
    pub tile_table: Vec<u8>,
    pub tiles: Vec<u8>,
    pub palette: Vec<u8>,
}

pub fn raw_shared(rom: Lorom<'_>) -> Result<Vec<u8>, Refused> {
    Reader::new(rom, "shared tileset block looks").decompressed(CRE_TILE_TABLE)
}

pub fn raw(rom: Lorom<'_>, id: TilesetId) -> Result<Raw, Refused> {
    let record = format!("tileset {}", id.0);
    let read = Reader::new(rom, &record);
    let index = tileset_index(id).ok_or_else(|| read.refused(Why::Unknown))?;
    let entry = read.advance(TILESET_POINTERS, usize::from(index.0).wrapping_mul(2))?;
    let address = RomAddress::new(TILESET_POINTERS.bank, read.word(entry)?);
    let [tile_table, tiles, palette] =
        [(0, "block looks"), (3, "tiles"), (6, "palette")].map(|(offset, part)| {
            let name = format!("tileset {} {part}", id.0);
            let record_reader = read.record(&name);
            let long = record_reader.array(record_reader.advance(address, offset)?)?;
            record_reader.decompressed(crate::rom::address_from_long(long))
        });
    Ok(Raw {
        tile_table: tile_table?,
        tiles: tiles?,
        palette: palette?,
    })
}

pub fn import(rom: Lorom<'_>, world: &World) -> Result<Tilesets, Refused> {
    let shared = SharedElements {
        looks: looks(&raw_shared(rom)?),
    };
    let sets = TILESETS
        .ids()
        .map(|id| {
            let raw = raw(rom, id)?;
            Ok(Tileset {
                id,
                sheet: sheet(&raw.tiles, Depth::Four)
                    .ok_or_else(|| tileset_fault(id, "tiles", Why::Layout))?,
                looks: looks(&raw.tile_table),
                palettes: palettes(&raw.palette)
                    .ok_or_else(|| tileset_fault(id, "palette", Why::Layout))?,
                block_source: block_source(world, id)?,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Tilesets { shared, sets })
}

fn block_source(world: &World, id: TilesetId) -> Result<BlockSource, Refused> {
    let mut areas = world
        .rooms()
        .filter(|room| {
            (0..=room.conditional.len())
                .filter_map(|place| room.version(place))
                .any(|version| version.tileset == id)
        })
        .map(|room| {
            if room.place.area == Area::Ceres {
                BlockSource::Own
            } else {
                BlockSource::SharedThenOwn
            }
        });
    let first = areas
        .next()
        .ok_or_else(|| tileset_fault(id, "room use", Why::Unknown))?;
    if areas.all(|source| source == first) {
        Ok(first)
    } else {
        Err(tileset_fault(id, "mixed shared elements", Why::Layout))
    }
}

fn looks(table: &[u8]) -> Vec<BlockLook> {
    table
        .as_chunks::<ENTRY_BYTES>()
        .0
        .iter()
        .map(|entry| {
            let (words, _) = entry.as_chunks::<2>();
            let mut cells = [Cell::default(); 4];
            for (out, &word) in cells.iter_mut().zip(words) {
                *out = cell(u16::from_le_bytes(word));
            }
            BlockLook::from_cells(cells)
        })
        .collect()
}

fn palettes(bytes: &[u8]) -> Option<PaletteSet> {
    let (rows, rest) = bytes.as_chunks::<ROW_BYTES>();
    if !rest.is_empty() {
        return None;
    }
    rows.iter()
        .map(|row| words::<ROW_COLOURS>(row))
        .collect::<Option<Vec<_>>>()
        .map(PaletteSet::from)
}

fn tileset_fault(id: TilesetId, part: &str, why: Why) -> Refused {
    Refused::new(&format!("tileset {} {part}", id.0), why)
}

#[cfg(test)]
mod tests;
