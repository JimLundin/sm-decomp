use super::display::RoomDisplay;
use crate::exact::art::{cell_word, planar_2bpp, planar_words};
use crate::exact::vram_map::{RoomRegion, RoomTarget, VideoLayout::Room, place, room_region};
use crate::state::video::{VRAM_WORDS, Video, VramWord};
use data::assets::art::{Cell, TILE_SIDE, TileSheet};
use data::assets::landing_site::{Graphics, OBJECT_LAYOUT};
use data::assets::shaft::PlatformTile;
use rooms::landing_load::Bytes;

pub(crate) const STANDARD_OBJECT_LENGTH: u16 = 0x4000;

pub(crate) fn standard_graphics(
    video: &mut Video,
    graphics: &Graphics,
    display: RoomDisplay,
) -> Option<()> {
    graphics.validate().ok()?;
    let background = StandardBackground::prepare(
        &graphics.background,
        place(Room(RoomTarget::StandardBg3)),
        super::tiles::word_bytes(room_region(RoomRegion::StandardBg3).len())?,
    )?;
    background.install(video, display);
    if matches!(display, RoomDisplay::Encode) {
        video.committed.set_tile_layout();
        video.batch.registers.set_tile_layout();
    }
    Some(())
}

pub(crate) struct StandardBackground {
    to: VramWord,
    words: Vec<u16>,
}

impl StandardBackground {
    pub(crate) fn byte_len(sheet: &TileSheet) -> Option<Bytes> {
        super::tiles::word_bytes(sheet.as_slice().len().checked_mul(TILE_SIDE)?)
    }

    pub(crate) fn prepare(sheet: &TileSheet, to: VramWord, Bytes(bytes): Bytes) -> Option<Self> {
        const WORD_BYTES: usize = size_of::<u16>();
        const TILE_BYTES: usize = TILE_SIDE * WORD_BYTES;
        let length = usize::try_from(bytes).ok()?;
        if !length.is_multiple_of(TILE_BYTES)
            || to.checked_span(length / WORD_BYTES)?.end > VRAM_WORDS
        {
            None
        } else {
            let tiles = sheet.as_slice().get(..length / TILE_BYTES)?;
            Some(Self {
                to,
                words: planar_2bpp(tiles)?,
            })
        }
    }

    pub(crate) fn install(self, video: &mut Video, display: RoomDisplay) {
        if matches!(display, RoomDisplay::Encode) {
            video.install_row(self.to, &self.words);
        }
    }
}

pub(crate) fn tileset(
    video: &mut Video,
    sheet: &TileSheet,
    display: RoomDisplay,
) -> Option<Vec<u16>> {
    let source = planar_words(sheet);
    let start = place(Room(RoomTarget::Tileset));
    let vram = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(start.checked_span(source.len())?)?;
    if matches!(display, RoomDisplay::Encode) {
        vram.copy_from_slice(&source);
    }
    Some(source)
}

pub(crate) fn opening_hud(
    video: &mut Video,
    cells: impl IntoIterator<Item = Cell>,
    display: RoomDisplay,
) -> Option<()> {
    let region = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(room_region(RoomRegion::OpeningHud))?;
    let words: Vec<u16> = cells
        .into_iter()
        .take(region.len())
        .map(cell_word)
        .collect();
    let slots = region.get_mut(..words.len())?;
    if matches!(display, RoomDisplay::Encode) {
        slots.copy_from_slice(&words);
    }
    Some(())
}

pub(crate) fn finish_standard_objects(
    video: &mut Video,
    sheet: &TileSheet,
    display: RoomDisplay,
) -> Option<()> {
    if OBJECT_LAYOUT.can_accept(sheet) {
        if matches!(display, RoomDisplay::Encode) {
            video.install_row(place(Room(RoomTarget::SpritePage)), &planar_words(sheet));
        }
        Some(())
    } else {
        None
    }
}

pub(crate) mod shaft;

pub(crate) fn platform(video: &mut Video, start: VramWord, tiles: [PlatformTile; 4]) -> Option<()> {
    let words = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(start.checked_span(tiles.len())?)?;
    let patched: Vec<u16> = words
        .iter()
        .zip(tiles)
        .map(|(&word, PlatformTile(tile))| (word & 0xff00) | u16::from(tile))
        .collect();
    words.copy_from_slice(&patched);
    Some(())
}
