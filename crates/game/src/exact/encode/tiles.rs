use crate::exact::art::{cell_word, planar_4bpp};
use crate::exact::vram_map::{
    LandingTarget, RIDLEY_RIBS, RoomTarget,
    VideoLayout::{LandingLoad, RidleyWarning, Room},
    WarningTarget, index, place,
};
use crate::state::video::{
    NmiBatch, VRAM_WORDS, Video, VramSource, VramStep, VramTransfer, VramWord,
};
use data::assets::art::{BackgroundPriority, Cell, PaletteRow, TileRef};
use data::assets::ridley_ribs::Strips;
use data::assets::ridley_warning::{Letter, Line, Place, SheetPatch};
use data::dma::{BusAddress, HUD_TILEMAP_BUFFER};
use data::map::MapCells;
use rooms::landing_load::{Bytes, CellPriority, ColourRow, MapCell, MapSquare, UploadDestination};
use std::ops::Range;
use types::Picture;

mod exposure;

pub use exposure::{ExposureTarget, commit_exposures, expose};

const TILE_WORDS: usize = 16;
const MAP_SIDE: usize = 32;

#[must_use]
pub fn warning_sheet_span(patch: &SheetPatch) -> Option<Range<usize>> {
    let first = usize::from(patch.first.0);
    if first >= 1024 || patch.tiles.0.is_empty() {
        return None;
    }
    let start = index(RidleyWarning(WarningTarget::Tiles))
        .checked_add(first.checked_mul(TILE_WORDS)?)?
        % VRAM_WORDS;
    let end = start.checked_add(patch.tiles.0.len().checked_mul(TILE_WORDS)?)?;
    Some(start..end)
}

#[must_use]
pub fn warning_sheet(vram: &mut [u16], patch: &SheetPatch) -> Option<Range<usize>> {
    let span = warning_sheet_span(patch)?;
    let words = vram.get_mut(span.clone())?;
    let bytes = planar_4bpp(&patch.tiles);
    for (word, &source) in words.iter_mut().zip(bytes.as_chunks::<2>().0) {
        *word = u16::from_le_bytes(source);
    }
    Some(span)
}

#[must_use]
pub fn warning_line(vram: &mut [u16], line: &Line) -> Option<Range<usize>> {
    cells(vram, line.first, &line.cells)
}

#[must_use]
pub fn warning_letter(vram: &mut [u16], letter: &Letter) -> Option<Range<usize>> {
    if let Some(glyph) = letter.glyph {
        return cells(vram, letter.place, std::slice::from_ref(&glyph));
    }
    let span = warning_text_span(letter.place, 1)?;
    vram.get(span.clone())?;
    Some(span)
}

pub(crate) fn publish_warning(
    video: &mut Video,
    art: &[SheetPatch],
    text: &[Letter],
) -> Option<()> {
    let mut updated = video.memory.vram.clone();
    for patch in art {
        warning_sheet(&mut updated, patch)?;
    }
    for glyph in text {
        warning_letter(&mut updated, glyph)?;
    }
    video.memory.vram = updated;
    Some(())
}

fn cells(vram: &mut [u16], place: Place, updates: &[Cell]) -> Option<Range<usize>> {
    let span = warning_text_span(place, updates.len())?;
    for (word, &cell) in vram.get_mut(span.clone())?.iter_mut().zip(updates) {
        *word = cell_word(cell);
    }
    Some(span)
}

#[must_use]
pub fn warning_text_span(place: Place, width: usize) -> Option<Range<usize>> {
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

pub fn queue_ribs(batch: &mut NmiBatch, strips: &Strips) {
    batch.vram.extend(
        RIDLEY_RIBS
            .into_iter()
            .zip(strips)
            .map(|(to, strip)| row_upload(to, strip.source, strip.words.to_vec())),
    );
}

const HUD_BUFFER_ROW: u16 = 1;
const ROW_WORDS: u16 = 32;
const WORD_BYTES: u16 = 2;

pub(crate) fn queue_overlay(batch: &mut NmiBatch, row: u16, cells: &[Cell]) {
    let base = place(Room(RoomTarget::OverlayMap));
    let to = VramWord(base.0.wrapping_add(row.wrapping_mul(ROW_WORDS)));
    let source = HUD_TILEMAP_BUFFER.advanced(
        row.wrapping_sub(HUD_BUFFER_ROW)
            .wrapping_mul(ROW_WORDS)
            .wrapping_mul(WORD_BYTES),
    );
    let words = cells.iter().copied().map(cell_word).collect();
    batch.vram.push(row_upload(to, source, words));
}

const fn row_upload(to: VramWord, from: BusAddress, words: Vec<u16>) -> VramTransfer {
    VramTransfer {
        to,
        step: VramStep::Row,
        source: VramSource::Words { from, words },
    }
}

#[must_use]
pub fn map_cell_word(cell: MapCell) -> u16 {
    cell_word(Cell {
        tile: TileRef(cell.tile.index()),
        palette: PaletteRow(cell.row.get()),
        priority: match cell.priority {
            CellPriority::Front => BackgroundPriority::Front,
            CellPriority::Behind => BackgroundPriority::Behind,
        },
        ..Cell::default()
    })
}

#[must_use]
pub fn map_word_cell(word: u16) -> Option<MapCell> {
    let cell = Cell::from_tilemap_word(word);
    if cell.flip_x.reversed() || cell.flip_y.reversed() {
        return None;
    }
    Some(MapCell {
        tile: Picture::new(cell.tile.0)?,
        row: ColourRow::new(cell.palette.0)?,
        priority: match cell.priority {
            BackgroundPriority::Front => CellPriority::Front,
            BackgroundPriority::Behind => CellPriority::Behind,
        },
    })
}

pub(crate) const fn upload_page(destination: UploadDestination) -> VramWord {
    place(LandingLoad(match destination {
        UploadDestination::HudPage => LandingTarget::HudPage,
        UploadDestination::SpritePage => LandingTarget::SpritePage,
    }))
}

pub(crate) fn word_bytes(words: usize) -> Option<Bytes> {
    u32::try_from(words)
        .ok()
        .and_then(|words| words.checked_mul(2))
        .map(Bytes)
}

pub(crate) fn map_squares(cells: &MapCells) -> std::collections::BTreeSet<MapSquare> {
    let mut squares = std::collections::BTreeSet::new();
    for (row, &word) in (0_u32..).zip(&cells.0) {
        let start = row.wrapping_mul(u64::BITS);
        squares.extend(
            (0..u64::BITS)
                .filter(|&column| word.wrapping_shr(column) & 1 != 0)
                .filter_map(|column| u16::try_from(start.wrapping_add(column)).ok())
                .map(MapSquare),
        );
    }
    squares
}

pub(crate) fn map_cells<'a>(squares: impl IntoIterator<Item = &'a MapSquare>) -> Option<MapCells> {
    let mut cells = MapCells::default();
    for square in squares {
        let index = u32::from(square.0);
        let word = cells
            .0
            .get_mut(usize::try_from(index.checked_div(u64::BITS)?).ok()?)?;
        *word |= 1_u64.wrapping_shl(index.checked_rem(u64::BITS)?);
    }
    Some(cells)
}

#[cfg(test)]
mod tests;

impl crate::production::played::zebes::Pages {
    pub(crate) fn install_video(&self, video: &mut Video) {
        self.install(&mut video.memory.vram);
    }

    pub fn install(&self, vram: &mut [u16]) {
        use crate::commit::write_words;
        use crate::exact::vram_map::{VideoLayout, ZebesTarget};

        for (word, &low) in vram.iter_mut().zip(&self.ship_map) {
            let [_, high] = word.to_le_bytes();
            *word = u16::from_le_bytes([low, high]);
        }
        write_words(
            vram,
            place(VideoLayout::Zebes(ZebesTarget::FlatMap)),
            1,
            self.flat_map.iter().copied(),
        );
        write_words(
            vram,
            place(VideoLayout::Zebes(ZebesTarget::Tiles)),
            1,
            self.zebes_tiles.iter().copied(),
        );
    }
}
