use crate::exact::art::{cell_word, planar_2bpp, planar_4bpp, planar_words};
use crate::exact::direct_dma::{Transfer, TransferPosition};
use crate::exact::encode::dma;
use crate::exact::vram_map::{
    RoomRegion, RoomTarget, VideoLayout::Room, index, place, room_region,
};
use crate::state::video::{VRAM_WORDS, Video, VramWord};
use data::assets::art::{Cell, TILE_SIDE, TileSheet};
use data::assets::landing_site::Graphics;
use data::assets::shaft::PlatformTile;
use data::dma::STANDARD_OBJECT_SOURCE;
use rooms::landing_load::Bytes;

pub(crate) const STANDARD_OBJECT_LENGTH: u16 = 0x4000;

pub(crate) const fn standard_object_transfer(to: VramWord, length: u16) -> Transfer {
    Transfer::new(STANDARD_OBJECT_SOURCE, to, length)
}

pub(crate) fn standard_object_bytes(sheet: &TileSheet) -> Option<Vec<u8>> {
    if !sheet.fits_4bpp() {
        return None;
    }
    let encoded = planar_4bpp(sheet);
    // The ROM-backed span ends when the source counter wraps within its bank.
    let rom_bytes = usize::from(STANDARD_OBJECT_SOURCE.offset.wrapping_neg());
    (encoded.len() == rom_bytes).then_some(encoded)
}

pub(crate) fn standard_graphics(
    video: &mut Video,
    graphics: &Graphics,
    (accepted, display): (u16, super::display::RoomDisplay),
) -> Option<Transfer> {
    let background = StandardBackground::prepare(
        &graphics.background,
        (
            place(Room(RoomTarget::StandardBg3)),
            super::tiles::word_bytes(room_region(RoomRegion::StandardBg3).len())?,
        ),
    )?;
    let source = standard_object_bytes(&graphics.sprites)?;
    let mut transfer =
        standard_object_transfer(place(Room(RoomTarget::SpritePage)), STANDARD_OBJECT_LENGTH);
    transfer
        .advance_with_display(
            &mut video.memory.vram,
            &source,
            (TransferPosition::ReadSelected(accepted), display),
        )
        .ok()?;
    background.install(video, display);
    dma::project_vram_channel(video, &transfer);
    display.stage(|| {
        video.committed.set_gameplay_tile_layout();
        video.batch.registers.set_gameplay_tile_layout();
    });
    Some(transfer)
}

pub(crate) struct StandardBackground {
    to: VramWord,
    words: Vec<u16>,
}

impl StandardBackground {
    pub(crate) fn byte_len(sheet: &TileSheet) -> Option<Bytes> {
        super::tiles::word_bytes(sheet.0.len().checked_mul(TILE_SIDE)?)
    }

    pub(crate) fn prepare(sheet: &TileSheet, (to, bytes): (VramWord, Bytes)) -> Option<Self> {
        const WORD_BYTES: usize = size_of::<u16>();
        const TILE_BYTES: usize = TILE_SIDE * WORD_BYTES;
        let bytes = usize::try_from(bytes.0).ok()?;
        if !bytes.is_multiple_of(TILE_BYTES)
            || usize::from(to.0).checked_add(bytes / WORD_BYTES)? > VRAM_WORDS
        {
            return None;
        }
        let tiles = sheet.0.get(..bytes / TILE_BYTES)?;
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
    let source: Vec<_> = planar_words(sheet).collect();
    let start = index(Room(RoomTarget::Tileset));
    let vram = video
        .memory
        .vram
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
    transfer: &mut Transfer,
    (sheet, mapped_ram): (&TileSheet, &[u8]),
    display: super::display::RoomDisplay,
) -> Option<()> {
    let mut source = standard_object_bytes(sheet)?;
    let available = u16::try_from(source.len().checked_add(mapped_ram.len())?).ok()?;
    if available > transfer.length {
        return None;
    }
    source.extend_from_slice(mapped_ram);
    transfer
        .advance_with_display(
            &mut video.memory.vram,
            &source,
            (TransferPosition::BetweenReads(available), display),
        )
        .ok()?;
    transfer
        .retire_with_display(&mut video.memory.vram, display)
        .ok()?;
    Some(())
}

pub(crate) mod shaft;

pub(crate) fn platform(video: &mut Video, start: VramWord, tiles: [PlatformTile; 4]) -> Option<()> {
    let words = video
        .memory
        .vram
        .get_mut(usize::from(start.0)..)
        .and_then(<[_]>::first_chunk_mut::<4>)?;
    for (word, PlatformTile(tile)) in words.iter_mut().zip(tiles) {
        *word = (*word & 0xff00) | u16::from(tile);
    }
    Some(())
}
