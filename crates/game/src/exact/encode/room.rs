use crate::exact::art::{cell_word, planar_2bpp, planar_words};
use crate::exact::vram_map::{
    RoomRegion, RoomTarget, VideoLayout::Room, index, place, room_region,
};
use crate::state::video::{VRAM_WORDS, Video, VramWord};
use data::assets::art::{Cell, TILE_SIDE, TileSheet};
use data::assets::landing_site::{Graphics, OBJECT_TILES};
use data::assets::shaft::PlatformTile;
use rooms::landing_load::Bytes;

pub(crate) const STANDARD_OBJECT_LENGTH: u16 = 0x4000;

pub(crate) fn standard_graphics(
    video: &mut Video,
    graphics: &Graphics,
    display: super::display::RoomDisplay,
) -> Option<()> {
    graphics.validate().ok()?;
    let background = StandardBackground::prepare(
        &graphics.background,
        (
            place(Room(RoomTarget::StandardBg3)),
            super::tiles::word_bytes(room_region(RoomRegion::StandardBg3).len())?,
        ),
    )?;
    background.install(video, display);
    display.stage(|| {
        video.committed.set_gameplay_tile_layout();
        video.batch.registers.set_gameplay_tile_layout();
    });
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

    pub(crate) fn prepare(sheet: &TileSheet, (to, bytes): (VramWord, Bytes)) -> Option<Self> {
        const WORD_BYTES: usize = size_of::<u16>();
        const TILE_BYTES: usize = TILE_SIDE * WORD_BYTES;
        let length = usize::try_from(bytes.0).ok()?;
        if !length.is_multiple_of(TILE_BYTES)
            || usize::from(to.0).checked_add(length / WORD_BYTES)? > VRAM_WORDS
        {
            return None;
        }
        let tiles = sheet.as_slice().get(..length / TILE_BYTES)?;
        Some(Self {
            to,
            words: planar_2bpp(tiles)?,
        })
    }

    pub(crate) fn install(self, video: &mut Video, display: super::display::RoomDisplay) {
        display.stage(|| video.install_row(self.to, self.words.into_iter()));
    }
}

pub(crate) fn tileset(
    video: &mut Video,
    sheet: &TileSheet,
    (shaft_shadow, display): (&mut Option<Box<[u16]>>, super::display::RoomDisplay),
) -> Option<()> {
    let source: Vec<u16> = planar_words(sheet).collect();
    let start = index(Room(RoomTarget::Tileset));
    let vram = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(start..start.checked_add(source.len())?)?;
    let shadow = source
        .get(room_region(RoomRegion::ShaftBg2Staging))
        .map(Box::from);
    display.stage(|| vram.copy_from_slice(&source));
    *shaft_shadow = shadow;
    Some(())
}

pub(crate) fn opening_hud(
    video: &mut Video,
    cells: impl IntoIterator<Item = Cell>,
    display: super::display::RoomDisplay,
) -> Option<()> {
    let words = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(room_region(RoomRegion::OpeningHud))?;
    display.stage(|| {
        for (slot, word) in words.iter_mut().zip(cells.into_iter().map(cell_word)) {
            *slot = word;
        }
    });
    Some(())
}

pub(crate) fn finish_standard_objects(
    video: &mut Video,
    sheet: &TileSheet,
    display: super::display::RoomDisplay,
) -> Option<()> {
    if sheet.as_slice().len() != OBJECT_TILES || !sheet.fits_4bpp() {
        return None;
    }
    display.stage(|| video.install_row(place(Room(RoomTarget::SpritePage)), planar_words(sheet)));
    Some(())
}

pub(crate) mod shaft;

pub(crate) fn platform(video: &mut Video, start: VramWord, tiles: [PlatformTile; 4]) -> Option<()> {
    let words = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(usize::from(start.0)..)
        .and_then(<[u16]>::first_chunk_mut::<4>)?;
    for (word, PlatformTile(tile)) in words.iter_mut().zip(tiles) {
        *word = (*word & 0xff00) | u16::from(tile);
    }
    Some(())
}
