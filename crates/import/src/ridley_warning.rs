//! Import the Ceres warning's pictures without exposing transfer descriptors to the engine.

use crate::art::{Depth, cell, sheet};
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::art::{Colour, TileRef};
use data::assets::ridley_warning::{
    Art, ForegroundArt, ForegroundPatch, Letter, Line, Place, SheetPatch,
};

const BANK: u8 = 0xa6;
const SPRITE_LIST: u16 = 0xc4cb;
const FOREGROUND_LIST: u16 = 0xc4fe;
const HEADING: u16 = 0xc15d;
const SUBTITLE_LIST: u16 = 0xc3b8;
const GLOW: u16 = 0xc1df;
const ENGLISH: u16 = 0xc450;
const TRANSFER_BYTES: u16 = 7;
const ENGLISH_TIMING: u16 = 1;
const ENGLISH_PLACE: u16 = 13;
const FOREGROUND_MAP: u16 = 0x5000;
const SPRITE_BASE: u16 = 0x6000;
const FOREGROUND_BASE: u16 = 0x6000;
const VRAM_WORDS: u16 = 0x8000;
const TILE_WORDS: u16 = 16;
const MAP_WIDTH: u16 = 32;

const SPRITES: [(u16, u16); 7] = [
    (0x7e00, 0x200),
    (0x7f00, 0x120),
    (0x7820, 0x200),
    (0x7920, 0x200),
    (0x7a20, 0x200),
    (0x7b20, 0x200),
    (0x7c20, 0x100),
];
const FOREGROUND: [(u16, u16); 8] = [
    (0x1820, 0x200),
    (0x1920, 0x200),
    (0x1a20, 0x200),
    (0x1b20, 0x200),
    (0x1c20, 0x100),
    (0x0d00, 0x200),
    (0x0e00, 0x200),
    (0x0f00, 0x200),
];
const SUBTITLE: [(u16, u16); 4] = [(0x528a, 24), (0x52aa, 24), (0x52ca, 22), (0x52ea, 22)];
const ENGLISH_ROWS: [(u16, u16); 3] = [(0x5105, 22), (0x5145, 18), (0x5185, 18)];

/// Read the artwork and validate each transfer against the destination sheet or map.
///
/// # Errors
/// Returns an error when a transfer, tile, caption or text slot is malformed.
pub fn import(rom: Lorom<'_>) -> Result<Art, Refused> {
    let read = Reader::new(rom, "Ceres warning sprite transfers");
    let sprites = transfer_list(read, SPRITE_LIST, SPRITES, |dest, bytes| {
        patch(read, dest, bytes, SPRITE_BASE, 512)
    })?;
    let read = read.record("Ceres warning foreground transfers");
    let foreground = transfer_list(read, FOREGROUND_LIST, FOREGROUND, |dest, bytes| {
        let art = if dest < 0x1000 {
            ForegroundArt::Doors
        } else {
            ForegroundArt::Lettering
        };
        Ok(ForegroundPatch {
            art,
            patch: patch(read, dest, bytes, FOREGROUND_BASE, 1024)?,
        })
    })?;
    if !sprites
        .iter()
        .skip(2)
        .zip(&foreground)
        .all(|(sprite, front)| sprite.tiles == front.patch.tiles)
    {
        return Err(read.refused(Why::Layout));
    }
    let read = read.record("Ceres warning heading");
    let heading = transfer(read, HEADING, (0x50cb, 18), |dest, bytes| {
        caption(read, dest, bytes, 6)
    })?;
    let read = read.record("Ceres warning subtitle");
    let subtitle = transfer_list(read, SUBTITLE_LIST, SUBTITLE, |dest, bytes| {
        caption(read, dest, bytes, 7)
    })?;
    let english = english(read.record("Ceres warning English text"))?;
    let cells = heading
        .cells
        .iter()
        .copied()
        .chain(subtitle.iter().flat_map(|row| row.cells.iter().copied()))
        .chain(english.iter().filter_map(|slot| slot.glyph));
    if !cells.into_iter().all(|cell| {
        // Sprites and the foreground share the room's initial tile base.
        sprites
            .iter()
            .chain(foreground.iter().map(|batch| &batch.patch))
            .any(|batch| {
                cell.tile
                    .0
                    .checked_sub(batch.first.0)
                    .is_some_and(|offset| usize::from(offset) < batch.tiles.0.len())
            })
    }) {
        return Err(read.record("Ceres warning lettering").refused(Why::Unknown));
    }
    let read = read.record("Ceres warning glow");
    let mut glow = [[Colour::BLACK; 3]; 16];
    let source = read.bytes(RomAddress::new(BANK, GLOW), 96)?;
    for (slot, words) in glow.iter_mut().zip(source.as_chunks::<6>().0) {
        *slot = crate::art::colours(words).ok_or_else(|| read.refused(Why::Range))?;
    }
    Ok(Art {
        sprites,
        foreground,
        heading,
        subtitle,
        english,
        glow,
    })
}

fn transfer_list<T, const N: usize>(
    read: Reader<'_>,
    mut offset: u16,
    shape: [(u16, u16); N],
    convert: impl Fn(u16, &[u8]) -> Result<T, Refused>,
) -> Result<[T; N], Refused> {
    let values = shape
        .into_iter()
        .map(|expected| {
            let value = transfer(read, offset, expected, &convert)?;
            offset = offset.wrapping_add(TRANSFER_BYTES);
            Ok(value)
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    if read.word(RomAddress::new(BANK, offset))? != 0 {
        return Err(read.refused(Why::Layout));
    }
    values.try_into().map_err(|_| read.refused(Why::Layout))
}

fn transfer<T>(
    read: Reader<'_>,
    offset: u16,
    shape: (u16, u16),
    convert: impl FnOnce(u16, &[u8]) -> Result<T, Refused>,
) -> Result<T, Refused> {
    let [
        size_lo,
        size_hi,
        source_lo,
        source_hi,
        page,
        dest_lo,
        dest_hi,
    ] = read.bytes(RomAddress::new(BANK, offset), usize::from(TRANSFER_BYTES))?
    else {
        return Err(read.refused(Why::Layout));
    };
    let size = u16::from_le_bytes([*size_lo, *size_hi]);
    let dest = u16::from_le_bytes([*dest_lo, *dest_hi]);
    if (dest, size) != shape {
        return Err(read.refused(Why::Layout));
    }
    let source = RomAddress::new(*page, u16::from_le_bytes([*source_lo, *source_hi]));
    convert(dest, read.bytes(source, usize::from(size))?)
}

fn patch(
    read: Reader<'_>,
    dest: u16,
    bytes: &[u8],
    base: u16,
    capacity: u16,
) -> Result<SheetPatch, Refused> {
    // Foreground tile addresses wrap from the room's base across the end of VRAM.
    let words = dest.wrapping_sub(base) & VRAM_WORDS.wrapping_sub(1);
    if !words.is_multiple_of(TILE_WORDS) {
        return Err(read.refused(Why::Layout));
    }
    let first = words / TILE_WORDS;
    let tiles = sheet(bytes, Depth::Four).ok_or_else(|| read.refused(Why::Layout))?;
    if tiles.0.len() > usize::from(capacity.saturating_sub(first)) {
        return Err(read.refused(Why::Layout));
    }
    Ok(SheetPatch {
        first: TileRef(first),
        tiles,
    })
}

fn place(dest: u16) -> Option<Place> {
    let offset = dest.checked_sub(FOREGROUND_MAP)?;
    (offset < MAP_WIDTH * MAP_WIDTH).then(|| {
        let [column, _] = (offset % MAP_WIDTH).to_le_bytes();
        let [row, _] = (offset / MAP_WIDTH).to_le_bytes();
        Place { column, row }
    })
}

fn caption(read: Reader<'_>, dest: u16, bytes: &[u8], palette: u8) -> Result<Line, Refused> {
    let first = place(dest).ok_or_else(|| read.refused(Why::Layout))?;
    let (words, tail) = bytes.as_chunks::<2>();
    if !tail.is_empty()
        || words.len() > usize::from(MAP_WIDTH.saturating_sub(u16::from(first.column)))
    {
        return Err(read.refused(Why::Layout));
    }
    let cells: Vec<_> = words
        .iter()
        .map(|&word| cell(u16::from_le_bytes(word)))
        .collect();
    if !cells
        .iter()
        .all(|cell| cell.priority && cell.palette.0 == palette)
    {
        return Err(read.refused(Why::Layout));
    }
    Ok(Line { first, cells })
}

fn english(read: Reader<'_>) -> Result<Vec<Letter>, Refused> {
    if read.word(RomAddress::new(BANK, ENGLISH))? != ENGLISH_TIMING
        || read.word(RomAddress::new(BANK, ENGLISH.wrapping_add(2)))? != 2
    {
        return Err(read.refused(Why::Layout));
    }
    let mut cursor = ENGLISH.wrapping_add(4);
    let mut slots = Vec::new();
    for (dest, count) in ENGLISH_ROWS {
        if read.word(RomAddress::new(BANK, cursor))? != ENGLISH_PLACE
            || read.word(RomAddress::new(BANK, cursor.wrapping_add(2)))? != dest
        {
            return Err(read.refused(Why::Layout));
        }
        cursor = cursor.wrapping_add(4);
        for (column, &letter) in
            (0..count).zip(read.bytes(RomAddress::new(BANK, cursor), usize::from(count))?)
        {
            let glyph = match letter {
                b' ' => None,
                b'A'..=b'Z' => Some(cell(
                    0x3582u16.wrapping_add(u16::from(letter.wrapping_sub(b'A'))),
                )),
                _ => return Err(read.refused(Why::Layout)),
            };
            slots.push(Letter {
                place: place(dest.wrapping_add(column)).ok_or_else(|| read.refused(Why::Layout))?,
                glyph,
                rest: if slots.is_empty() { 0 } else { 2 },
            });
        }
        cursor = cursor.wrapping_add(count);
    }
    if read.word(RomAddress::new(BANK, cursor))? != 0 {
        return Err(read.refused(Why::Layout));
    }
    Ok(slots)
}

#[cfg(test)]
mod tests;
