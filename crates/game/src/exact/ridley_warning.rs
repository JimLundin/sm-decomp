use crate::exact::art::planar_4bpp;
use crate::exact::vram_map::{VideoLayout::RidleyWarning, WarningTarget, index};
use crate::state::video::VRAM_WORDS;
use data::assets::art::Cell;
use data::assets::ridley_warning::{Letter, Line, Place, SheetPatch};
use std::ops::Range;

const TILE_WORDS: usize = 16;
const MAP_SIDE: usize = 32;

#[must_use]
pub fn sheet(vram: &mut [u16], patch: &SheetPatch) -> Option<Range<usize>> {
    let first = usize::from(patch.first.0);
    if first >= 1024 || patch.tiles.0.is_empty() {
        return None;
    }
    let start = index(RidleyWarning(WarningTarget::Tiles))
        .checked_add(first.checked_mul(TILE_WORDS)?)?
        % VRAM_WORDS;
    let end = start.checked_add(patch.tiles.0.len().checked_mul(TILE_WORDS)?)?;
    let span = start..end;
    let words = vram.get_mut(span.clone())?;
    let bytes = planar_4bpp(&patch.tiles);
    for (word, &source) in words.iter_mut().zip(bytes.as_chunks::<2>().0) {
        *word = u16::from_le_bytes(source);
    }
    Some(span)
}

#[must_use]
pub fn line(vram: &mut [u16], line: &Line) -> Option<Range<usize>> {
    cells(vram, line.first, &line.cells)
}

#[must_use]
pub fn letter(vram: &mut [u16], letter: &Letter) -> Option<Range<usize>> {
    if let Some(glyph) = letter.glyph {
        return cells(vram, letter.place, std::slice::from_ref(&glyph));
    }
    let span = map_span(letter.place, 1)?;
    vram.get(span.clone())?;
    Some(span)
}

fn cells(vram: &mut [u16], place: Place, updates: &[Cell]) -> Option<Range<usize>> {
    let span = map_span(place, updates.len())?;
    for (word, &cell) in vram.get_mut(span.clone())?.iter_mut().zip(updates) {
        *word = crate::exact::art::cell_word(cell);
    }
    Some(span)
}

fn map_span(place: Place, width: usize) -> Option<Range<usize>> {
    let column = usize::from(place.column);
    let row = usize::from(place.row);
    if width == 0 || column.checked_add(width)? > MAP_SIDE || row >= MAP_SIDE {
        return None;
    }
    let start = index(RidleyWarning(WarningTarget::Map))
        .checked_add(row.checked_mul(MAP_SIDE)?)?
        .checked_add(column)?;
    Some(start..start.checked_add(width)?)
}
