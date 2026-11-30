//! The importer: the registered tilesets and the shared elements from the ROM, the only code
//! that knows where the original keeps them and how it packs them.
//!
//! The room state's tileset byte indexes the tileset pointers to a tileset's three tables: its
//! tile table, its tiles and its palette, each compressed. Decompressed, the tile table holds
//! four tilemap words per block, the tiles are 4bpp planar, 32 bytes a tile, and the palette is
//! a colour word per colour. Outside Ceres the common room elements' tile table fills the
//! first blocks and the tileset's follows it; in Ceres the tileset's starts at block 0. The
//! importer writes `data::assets::tilesets`' records, and the round trip back to the bytes
//! is `game::exact`'s, which the verifier checks against [`raw`] (K1).

use crate::art::{Depth, cell, sheet, words};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::{BlockLook, Cell, PaletteSet, ROW_COLOURS};
use data::assets::tilesets::{SharedElements, TILESETS, Tileset, Tilesets};
use data::assets::world::World;
use data::id::TilesetId;
use data::room::Area;

use crate::world::tileset_index;

/// The tileset pointers: a word per tileset.
const TILESET_POINTERS: RomAddress = RomAddress::new(0x8f, 0xe7a7);
/// The common room elements' compressed tile table.
const CRE_TILE_TABLE: RomAddress = RomAddress::new(0xb9, 0xa09d);
/// The bytes of a tile table entry: four words.
const ENTRY_BYTES: usize = 8;
/// The bytes of a palette row: a word a colour.
const ROW_BYTES: usize = 32;

/// A tileset's place in the original's tileset table: the room state's tileset byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TilesetIndex(pub u8);

/// A tileset's three tables, decompressed, as the original uploads them: the bytes the records
/// re-encode to (verification only, K1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raw {
    /// The tile table: four tilemap words a block.
    pub tile_table: Vec<u8>,
    /// The tiles, 4bpp planar.
    pub tiles: Vec<u8>,
    /// The palette: a colour word a colour.
    pub palette: Vec<u8>,
}

/// The common room elements' tile table, decompressed (verification only, K1).
///
/// # Errors
///
/// [`Refused`] when the table is outside the image or doesn't decompress.
pub fn raw_shared(rom: Lorom<'_>) -> Result<Vec<u8>, Refused> {
    Reader::new(rom, "shared tileset block looks").decompressed(CRE_TILE_TABLE)
}

/// Tileset `id`'s three tables, decompressed (verification only, K1).
///
/// # Errors
///
/// [`Refused`] when the tileset isn't registered, or a pointer or a table is outside the
/// image or doesn't decompress.
pub fn raw(rom: Lorom<'_>, id: TilesetId) -> Result<Raw, Refused> {
    let record = format!("tileset {}", id.0);
    let read = Reader::new(rom, &record);
    let index = tileset_index(id).ok_or_else(|| read.refused(Why::Unknown))?;
    let entry = read.advance(TILESET_POINTERS, usize::from(index.0).wrapping_mul(2))?;
    let record = RomAddress::new(TILESET_POINTERS.bank, read.word(entry)?);
    let [tile_table, tiles, palette] =
        [(0, "block looks"), (3, "tiles"), (6, "palette")].map(|(offset, part)| {
            let name = format!("tileset {} {part}", id.0);
            let read = read.record(&name);
            let long = read.array(read.advance(record, offset)?)?;
            read.decompressed(crate::rom::address_from_long(long))
        });
    Ok(Raw {
        tile_table: tile_table?,
        tiles: tiles?,
        palette: palette?,
    })
}

/// Every registered tileset and the shared elements, from the ROM; whether a tileset uses
/// the shared elements comes from where `world`'s rooms draw with it.
///
/// # Errors
///
/// [`Refused`] when a table doesn't import, or no room or rooms both in and outside
/// Ceres draw with a tileset.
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
                uses_shared: uses_shared(world, id)?,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Tilesets { shared, sets })
}

/// Whether tileset `id` draws the shared elements first: the original loads them for every
/// room outside Ceres.
fn uses_shared(world: &World, id: TilesetId) -> Result<bool, Refused> {
    let mut areas = world.rooms().filter_map(|room| {
        let drawn = (0..=room.conditional.len())
            .filter_map(|place| room.version(place))
            .any(|version| version.tileset == id);
        drawn.then_some(room.place.area != Area::Ceres)
    });
    let first = areas
        .next()
        .ok_or_else(|| tileset_fault(id, "room use", Why::Unknown))?;
    if areas.all(|outside| outside == first) {
        Ok(first)
    } else {
        Err(tileset_fault(id, "mixed shared elements", Why::Layout))
    }
}

/// The block looks of a tile table, four words an entry. A trailing part entry describes no
/// block.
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

/// The palette rows of colour words, or `None` if they end partway through a row.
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

// ROM sources for the data above, kept out of the public docs (the original's bank and RAM
// addresses): bank $82 log, load state header `$82:DEF2`: the room state's tileset byte
// indexes the tileset pointers (`$8F:E7A7`, a bank $8F word each) to a tileset's three long
// pointers (tile table, tiles, palette; `$07C0`, `$07C3`, `$07C6`). Loading the level data
// (`$82:E7D3`) decompresses the tile table into `$7E:A000`: outside Ceres, the common room
// elements' table (`$B9:A09D`) there first and the tileset's after it at `$7E:A800`. A block's
// entry is four words, top left, top right, bottom left, bottom right; the BG graphics updates
// (bank $80 log, `$80:A3DF`) read them by the block's ten-bit tile number.
