use crate::exact::art::{TILE_WORDS, VideoFault, cell_word, planar_words, write_planar_sheet};
use crate::exact::vram_map::{
    LandingTarget, RoomTarget, StationTarget,
    VideoLayout::{LandingLoad, RidleyWarning, Room, Station, Zebes},
    WarningTarget, ZebesTarget, index, place,
};
use crate::state::video::{NmiBatch, VRAM_WORDS, Video, VramStep, VramTransfer, VramWord};
use data::assets::art::{
    AffineTileIndex, BackgroundPriority, Cell, PaletteRow, Tile, TileRef, TileSheet,
};
use data::assets::explosion::{
    AFFINE_DRAWING_CELLS, AFFINE_PAGE_CELLS, STATION_PLANE_LAYOUT, STATION_SPRITE_LAYOUT,
    StationMap,
};
use data::assets::ridley_warning::{Letter, Line, Place, SheetPatch};
use data::level::AxisFlip;
use data::map::MapCells;
use rooms::landing_load::{Bytes, CellPriority, ColourRow, MapCell, MapSquare, UploadDestination};
use std::ops::Range;
use types::Picture;

mod exposure;

pub use exposure::{ExposureTarget, commit_exposures, expose};

const MAP_SIDE: usize = 32;

#[must_use]
pub fn warning_sheet_span(patch: &SheetPatch) -> Option<Range<usize>> {
    let TileRef(tile) = patch.first;
    let first = usize::from(tile);
    if first >= 1024 || patch.tiles.as_slice().is_empty() {
        None
    } else {
        let start = index(RidleyWarning(WarningTarget::Tiles))
            .checked_add(first.checked_mul(TILE_WORDS)?)?
            % VRAM_WORDS;
        let end = start.checked_add(patch.tiles.as_slice().len().checked_mul(TILE_WORDS)?)?;
        Some(start..end)
    }
}

#[must_use]
pub fn warning_sheet(vram: &mut [u16], patch: &SheetPatch) -> Option<Range<usize>> {
    let span = warning_sheet_span(patch)?;
    let words = vram.get_mut(span.clone())?;
    write_planar_sheet(&patch.tiles, words).ok()?;
    Some(span)
}

#[must_use]
pub fn warning_line(vram: &mut [u16], line: &Line) -> Option<Range<usize>> {
    cells(vram, line.first, &line.cells)
}

#[must_use]
pub fn warning_letter(vram: &mut [u16], letter: &Letter) -> Option<Range<usize>> {
    match letter.glyph {
        Some(glyph) => cells(vram, letter.place, std::slice::from_ref(&glyph)),
        None => {
            let span = warning_text_span(letter.place, 1)?;
            let _ = vram.get(span.clone())?;
            Some(span)
        }
    }
}

pub(crate) fn publish_warning(
    video: &mut Video,
    art: &[SheetPatch],
    text: &[Letter],
) -> Result<(), VideoFault> {
    let mut updated = video.memory.vram.clone();
    for patch in art {
        let _ = warning_sheet(updated.as_mut_slice(), patch).ok_or(VideoFault::ArtRejected)?;
    }
    for glyph in text {
        let _ = warning_letter(updated.as_mut_slice(), glyph).ok_or(VideoFault::OutsideVram)?;
    }
    video.memory.upload_vram(updated);
    Ok(())
}

fn cells(vram: &mut [u16], place: Place, updates: &[Cell]) -> Option<Range<usize>> {
    let span = warning_text_span(place, updates.len())?;
    let words: Vec<u16> = updates.iter().copied().map(cell_word).collect();
    crate::exact::copy_prefix(vram.get_mut(span.clone())?, &words);
    Some(span)
}

#[must_use]
pub fn warning_text_span(place: Place, width: usize) -> Option<Range<usize>> {
    let column = usize::from(place.column);
    let row = usize::from(place.row);
    if width == 0 || column.checked_add(width)? > MAP_SIDE || row >= MAP_SIDE {
        None
    } else {
        let start = index(RidleyWarning(WarningTarget::Map))
            .checked_add(row.checked_mul(MAP_SIDE)?)?
            .checked_add(column)?;
        Some(start..start.checked_add(width)?)
    }
}

const ROW_WORDS: u16 = 32;

pub(crate) fn queue_overlay(batch: &mut NmiBatch, row: u16, cells: &[Cell]) {
    let base = place(Room(RoomTarget::OverlayMap));
    let to = base.wrapping_offset(row.wrapping_mul(ROW_WORDS));
    batch.vram.push(VramTransfer {
        to,
        step: VramStep::Row,
        words: cells.iter().copied().map(cell_word).collect(),
    });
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
    match Cell::from_tilemap_word(word) {
        Cell {
            tile: TileRef(tile),
            palette: PaletteRow(palette),
            priority,
            flip_x: AxisFlip::Normal,
            flip_y: AxisFlip::Normal,
        } => Some(MapCell {
            tile: Picture::new(tile)?,
            row: ColourRow::new(palette)?,
            priority: match priority {
                BackgroundPriority::Front => CellPriority::Front,
                BackgroundPriority::Behind => CellPriority::Behind,
            },
        }),
        _ => None,
    }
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
        .and_then(|count| count.checked_mul(2))
        .map(Bytes)
}

pub(crate) fn map_squares(MapCells(rows): &MapCells) -> std::collections::BTreeSet<MapSquare> {
    (0..u16::from(data::map::MAP_ROWS))
        .flat_map(|row| row_squares(rows, row))
        .collect()
}

fn row_squares(rows: &[u64], row: u16) -> Vec<MapSquare> {
    let start = row.strict_mul(u16::from(data::map::MAP_COLUMNS));
    let word = rows.get(usize::from(row)).copied().unwrap_or(0);
    (0..u16::from(data::map::MAP_COLUMNS))
        .filter(|&column| word.wrapping_shr(u32::from(column)) & 1 != 0)
        .map(|column| MapSquare(start.strict_add(column)))
        .collect()
}

pub(crate) fn map_cells(squares: &std::collections::BTreeSet<MapSquare>) -> Option<MapCells> {
    let MapCells(empty) = MapCells::default();
    let bits = squares
        .iter()
        .map(|&MapSquare(square)| MapBit::at(&empty, u32::from(square)))
        .collect::<Option<Vec<MapBit>>>()?;
    let words: Vec<u64> = (0..empty.len()).map(|row| row_word(&bits, row)).collect();
    Some(MapCells(words.try_into().ok()?))
}

fn row_word(bits: &[MapBit], row: usize) -> u64 {
    bits.iter()
        .filter(|bit| bit.row == row)
        .fold(0, |word, bit| word | bit.mask)
}

struct MapBit {
    row: usize,
    mask: u64,
}

impl MapBit {
    fn at(rows: &[u64], index: u32) -> Option<Self> {
        let row = usize::try_from(index.checked_div(u64::BITS)?).ok()?;
        let _ = rows.get(row)?;
        Some(Self {
            row,
            mask: 1_u64.wrapping_shl(index.checked_rem(u64::BITS)?),
        })
    }
}

#[cfg(test)]
mod tests;

pub fn station_pages(
    video: &mut Video,
    map: &StationMap,
    graphics: &TileSheet,
    sprites: &TileSheet,
) -> Result<(), VideoFault> {
    if !map.is_within_page()
        || !STATION_PLANE_LAYOUT.can_accept(graphics)
        || !STATION_SPRITE_LAYOUT.can_accept(sprites)
    {
        Err(VideoFault::ArtRejected)
    } else {
        station_page(video, map, graphics)?;
        station_sprites(video, sprites);
        Ok(())
    }
}

fn station_sprites(video: &mut Video, sprites: &TileSheet) {
    crate::commit::write_words(
        video.memory.vram.as_mut_slice(),
        place(Station(StationTarget::SpritePage)),
        1,
        &planar_words(sprites),
    );
}

fn station_page(
    video: &mut Video,
    map: &StationMap,
    graphics: &TileSheet,
) -> Result<(), VideoFault> {
    let base = place(Station(StationTarget::UpperMap));
    let map_cells = map.drawing.iter().chain(std::iter::repeat(&map.outside));
    let pixels = graphics
        .as_slice()
        .iter()
        .flat_map(|Tile(rows)| rows)
        .flatten()
        .copied();
    let vram = video.memory.vram.as_mut_slice();
    let page = base
        .checked_span(AFFINE_PAGE_CELLS)
        .and_then(|span| vram.get_mut(span))
        .ok_or(VideoFault::OutsideVram)?;
    let words: Vec<u16> = map_cells
        .zip(pixels)
        .take(page.len())
        .map(|(&AffineTileIndex(tile), pixel)| u16::from_le_bytes([tile, pixel]))
        .collect();
    crate::exact::copy_prefix(page, &words);
    Ok(())
}

const LABEL_ROWS: usize = 30;

fn label_rows(video: &mut Video) -> Result<&mut [[u16; MAP_SIDE]], VideoFault> {
    let start = index(Station(StationTarget::Label));
    let cells = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(start..start.strict_add(LABEL_ROWS.strict_mul(MAP_SIDE)))
        .ok_or(VideoFault::OutsideVram)?;
    Ok(cells.as_chunks_mut::<MAP_SIDE>().0)
}

pub(crate) fn clear_label(video: &mut Video) -> Result<(), VideoFault> {
    label_rows(video)?.fill([0; MAP_SIDE]);
    Ok(())
}

pub(crate) fn station_letter(
    video: &mut Video,
    letter: scenes::flight::state::TypedLetter,
    art: &data::assets::flight::Art,
) -> Result<(), VideoFault> {
    let cell = art
        .letters
        .get(&letter.letter)
        .ok_or(VideoFault::ArtMissing)?;
    let row = usize::from(letter.place.row);
    let column = usize::from(letter.place.column);
    let target = label_rows(video)?
        .get_mut(row)
        .and_then(|line| line.get_mut(column))
        .ok_or(VideoFault::OutsideVram)?;
    *target = cell_word(*cell);
    Ok(())
}

pub fn station_drawing(
    video: &mut Video,
    region: scenes::explosion::MapRegion,
    map: &[AffineTileIndex],
) -> Result<(), VideoFault> {
    use scenes::explosion::MapRegion;

    let target = match region {
        MapRegion::Upper => StationTarget::UpperMap,
        MapRegion::Lower => StationTarget::LowerMap,
    };
    affine_drawing(video, target, map)
}

fn affine_drawing(
    video: &mut Video,
    target: StationTarget,
    map: &[AffineTileIndex],
) -> Result<(), VideoFault> {
    if map.len() == AFFINE_DRAWING_CELLS {
        crate::exact::art::affine_map_patch(
            video.memory.vram.as_mut_slice(),
            index(Station(target)),
            map,
        )
    } else {
        Err(VideoFault::ArtRejected)
    }
}

pub fn zebes_pages(video: &mut Video, pages: &data::assets::zebes::Art) -> Result<(), VideoFault> {
    use crate::commit::write_words;

    pages.validate().map_err(|_| VideoFault::ArtRejected)?;
    affine_drawing(video, StationTarget::UpperMap, &pages.ship_map)?;
    let vram = video.memory.vram.as_mut_slice();
    write_words(
        vram,
        place(Zebes(ZebesTarget::FlatMap)),
        1,
        &pages
            .flat_map
            .iter()
            .copied()
            .map(cell_word)
            .collect::<Vec<u16>>(),
    );
    write_words(
        vram,
        place(Zebes(ZebesTarget::Tiles)),
        1,
        &planar_words(&pages.zebes_tiles),
    );
    Ok(())
}
