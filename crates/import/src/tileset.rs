use crate::art::{Depth, cell, sheet};
use crate::reader::{Reader, Refused, Why, word_rows};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::{BlockLook, PaletteSet};
use data::assets::tilesets::{BlockSource, SharedElements, Tileset, Tilesets};
use data::assets::world::World;
use data::room::Area;
use rooms::loader::TilesetId;

use crate::world::tileset_index;

pub(crate) const TILESETS: [TilesetId; 7] = {
    use data::assets::tilesets::{
        BRINSTAR, CERES, CERES_ELEVATOR, CERES_ELEVATOR_ESCAPE, CERES_ESCAPE, CERES_RIDLEY,
        CERES_RIDLEY_ESCAPE,
    };
    [
        BRINSTAR,
        CERES,
        CERES_ESCAPE,
        CERES_ELEVATOR,
        CERES_ELEVATOR_ESCAPE,
        CERES_RIDLEY,
        CERES_RIDLEY_ESCAPE,
    ]
};

const TILESET_POINTERS: RomAddress = RomAddress::new(0x8f, 0xe7a7);
const CRE_TILE_TABLE: RomAddress = RomAddress::new(0xb9, 0xa09d);
const ENTRY_BYTES: usize = 8;
const ROW_BYTES: usize = 32;
const ENTRY_WORDS: usize = ENTRY_BYTES / size_of::<u16>();
const PALETTE_WORDS: usize = ROW_BYTES / size_of::<u16>();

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
    let TilesetId(number) = id;
    let record = format!("tileset {number}");
    let read = Reader::new(rom, &record);
    let TilesetIndex(index) = tileset_index(id).ok_or_else(|| read.refused(Why::Unknown))?;
    let entry = read.advance(TILESET_POINTERS, usize::from(index).wrapping_mul(2))?;
    let address = RomAddress::new(TILESET_POINTERS.bank, read.word(entry)?);
    let read_part = |offset, part| {
        let name = format!("tileset {number} {part}");
        let record_reader = read.record(&name);
        let long = record_reader.array(record_reader.advance(address, offset)?)?;
        record_reader.decompressed(crate::rom::address_from_long(long))
    };
    let tile_table = read_part(0, "block looks");
    let tiles = read_part(3, "tiles");
    let palette = read_part(6, "palette");
    Ok(Raw {
        tile_table: tile_table?,
        tiles: tiles?,
        palette: palette?,
    })
}

pub fn import(rom: Lorom<'_>, world: &World) -> Result<Tilesets, Refused> {
    let shared = SharedElements {
        looks: looks(&raw_shared(rom)?)
            .ok_or_else(|| Refused::new("shared tileset block looks", Why::Layout))?,
    };
    let rows = TILESETS
        .into_iter()
        .map(|key| {
            Ok(types::keyed::Row {
                key,
                value: tileset(rom, world, key)?,
            })
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    let sets =
        types::keyed::Table::new(rows).map_err(|_| Refused::new("tileset keys", Why::Layout))?;
    Ok(Tilesets { shared, sets })
}

fn tileset(rom: Lorom<'_>, world: &World, id: TilesetId) -> Result<Tileset, Refused> {
    let raw = raw(rom, id)?;
    Ok(Tileset {
        sheet: sheet(&raw.tiles, Depth::Four)
            .ok_or_else(|| tileset_fault(id, "tiles", Why::Layout))?,
        looks: looks(&raw.tile_table)
            .ok_or_else(|| tileset_fault(id, "block looks", Why::Layout))?,
        palettes: palettes(&raw.palette)
            .ok_or_else(|| tileset_fault(id, "palette", Why::Layout))?,
        block_source: block_source(world, id)?,
    })
}

fn has_tileset(room: &data::assets::world::Room, id: TilesetId) -> bool {
    (0..=room.conditional.len())
        .filter_map(|place| room.version(place))
        .any(|version| version.tileset == id)
}

fn room_block_source(room: &data::assets::world::Room) -> BlockSource {
    if room.place.area == Area::Ceres {
        BlockSource::Own
    } else {
        BlockSource::SharedThenOwn
    }
}

fn block_source(world: &World, id: TilesetId) -> Result<BlockSource, Refused> {
    let mut areas = world
        .rooms()
        .map(|row| &row.value)
        .filter(|room| has_tileset(room, id))
        .map(room_block_source);
    let first = areas
        .next()
        .ok_or_else(|| tileset_fault(id, "room use", Why::Unknown))?;
    if areas.all(|source| source == first) {
        Ok(first)
    } else {
        Err(tileset_fault(id, "mixed shared elements", Why::Layout))
    }
}

fn looks(table: &[u8]) -> Option<Vec<BlockLook>> {
    let entries = word_rows::<ENTRY_WORDS>(table)?;
    Some(
        entries
            .iter()
            .map(|entry| BlockLook::from_cells(entry.map(u16::from_le_bytes).map(cell)))
            .collect(),
    )
}

fn palettes(bytes: &[u8]) -> Option<PaletteSet> {
    let rows = word_rows::<PALETTE_WORDS>(bytes)?;
    Some(PaletteSet::from(Vec::from_iter(
        rows.iter().map(|row| row.map(u16::from_le_bytes)),
    )))
}

fn tileset_fault(id: TilesetId, part: &str, why: Why) -> Refused {
    Refused::new(&format!("tileset {} {part}", id.0), why)
}

#[cfg(test)]
mod tests;
