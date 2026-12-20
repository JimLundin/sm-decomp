use crate::exact::art::{TILE_WORDS, cell_word, planar_words};
use crate::exact::vram_map::{
    LandingTarget, RoomTarget, StationTarget,
    VideoLayout::{LandingLoad, RidleyWarning, Room, Station, Zebes},
    WarningTarget, ZebesTarget, index, place,
};
use crate::state::video::{
    NmiBatch, VRAM_WORDS, Video, VramSource, VramStep, VramTransfer, VramWord,
};
use data::assets::art::{
    AffineTileIndex, BackgroundPriority, Cell, PaletteRow, TileRef, TileSheet,
};
use data::assets::explosion::StationMap;
use data::assets::ridley_warning::{Letter, Line, Place, SheetPatch};
use data::dma::{BusAddress, HUD_TILEMAP_BUFFER};
use data::map::MapCells;
use rooms::landing_load::{Bytes, CellPriority, ColourRow, MapCell, MapSquare, UploadDestination};
use std::ops::Range;
use types::Picture;

mod exposure;

pub use exposure::{ExposureTarget, commit_exposures, expose};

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
    for (word, source) in words.iter_mut().zip(planar_words(&patch.tiles)) {
        *word = source;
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

const AFFINE_PAGE_CELLS: usize = 0x4000;
const AFFINE_DRAWING_CELLS: usize = 0x300;
const SCENE_SHEET_TILES: usize = 512;

pub(crate) fn station_pages(
    video: &mut Video,
    map: &StationMap,
    graphics: &TileSheet,
    sprites: &TileSheet,
) -> Option<()> {
    use data::assets::art::TILE_SIDE;

    if map.drawing.len() > AFFINE_PAGE_CELLS
        || graphics.0.len() != AFFINE_PAGE_CELLS / (TILE_SIDE * TILE_SIDE)
        || sprites.0.len() != SCENE_SHEET_TILES
        || !sprites.fits_4bpp()
        || video.memory.vram.len() != VRAM_WORDS
    {
        return None;
    }
    let base = index(Station(StationTarget::UpperMap));
    let map_cells = map.drawing.iter().chain(std::iter::repeat(&map.outside));
    let pixels = graphics.0.iter().flat_map(|tile| tile.0).flatten();
    let words = video
        .memory
        .vram
        .get_mut(base..base.checked_add(AFFINE_PAGE_CELLS)?)?;
    for ((word, cell), pixel) in words.iter_mut().zip(map_cells).zip(pixels) {
        *word = u16::from_le_bytes([cell.0, pixel]);
    }
    crate::commit::write_words(
        &mut video.memory.vram,
        place(Station(StationTarget::SpritePage)),
        1,
        planar_words(sprites),
    );
    Some(())
}

pub(crate) fn station_drawing(
    video: &mut Video,
    region: scenes::explosion::MapRegion,
    map: &[AffineTileIndex],
) -> Option<()> {
    use scenes::explosion::MapRegion;

    let target = match region {
        MapRegion::Upper => StationTarget::UpperMap,
        MapRegion::Lower => StationTarget::LowerMap,
    };
    affine_drawing(video, target, map)
}

fn affine_drawing(video: &mut Video, target: StationTarget, map: &[AffineTileIndex]) -> Option<()> {
    if map.len() != AFFINE_DRAWING_CELLS {
        return None;
    }
    crate::exact::art::affine_map_patch(
        &mut video.memory.vram,
        index(Station(target)),
        map.iter().copied(),
    )
}

pub(crate) fn zebes_pages(video: &mut Video, pages: &data::assets::zebes::Zebes) -> Option<()> {
    use crate::commit::write_words;

    if pages.flat_map.len() != MAP_SIDE * MAP_SIDE
        || pages.zebes_tiles.0.len() != SCENE_SHEET_TILES
        || !pages.zebes_tiles.fits_4bpp()
        || video.memory.vram.len() != VRAM_WORDS
    {
        return None;
    }
    affine_drawing(video, StationTarget::UpperMap, &pages.ship_map)?;
    let vram = &mut video.memory.vram;
    write_words(
        vram,
        place(Zebes(ZebesTarget::FlatMap)),
        1,
        pages.flat_map.iter().copied().map(cell_word),
    );
    write_words(
        vram,
        place(Zebes(ZebesTarget::Tiles)),
        1,
        planar_words(&pages.zebes_tiles),
    );
    Some(())
}
