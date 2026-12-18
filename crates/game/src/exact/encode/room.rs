use crate::exact::art::{cell_word, planar_4bpp};
use crate::exact::direct_dma::{Transfer, TransferPosition};
use crate::exact::encode::dma;
use crate::exact::vram_map::{
    RoomRegion, RoomTarget, VideoLayout::Room, index, place, room_region,
};
use crate::state::video::{VRAM_WORDS, Video, VramWord};
use data::assets::art::{Cell, TileSheet};
use data::assets::landing_site::Graphics;
use data::assets::shaft::OVERLAY_BYTES;

pub(crate) fn shaft_overlay(
    video: &mut Video,
    bytes: &[u8; OVERLAY_BYTES],
    display: super::display::RoomDisplay,
) -> Option<()> {
    if video.memory.vram.len() != VRAM_WORDS {
        return None;
    }
    let words = video
        .memory
        .vram
        .get_mut(room_region(RoomRegion::ShaftOverlay))?;
    display.stage(|| {
        for (word, &source) in words.iter_mut().zip(bytes.as_chunks::<2>().0) {
            *word = u16::from_le_bytes(source);
        }
    });
    Some(())
}

pub(crate) fn standard_graphics(
    video: &mut Video,
    graphics: &Graphics,
    (accepted, display): (u16, super::display::RoomDisplay),
) -> Option<Transfer> {
    let background = graphics
        .background
        .get(..room_region(RoomRegion::StandardBg3).len())?;
    let mut transfer = Transfer::new(
        graphics.sprite_source,
        place(Room(RoomTarget::SpritePage)),
        graphics.sprite_length,
    );
    transfer
        .advance_with_display(
            &mut video.memory.vram,
            &graphics.sprites,
            (TransferPosition::ReadSelected(accepted), display),
        )
        .ok()?;
    let bg3 = video
        .memory
        .vram
        .get_mut(room_region(RoomRegion::StandardBg3))?;
    display.stage(|| bg3.copy_from_slice(background));
    dma::project_vram_channel(video, &transfer);
    display.stage(|| {
        video.committed.set_gameplay_tile_layout();
        video.batch.registers.set_gameplay_tile_layout();
    });
    Some(transfer)
}

pub(crate) fn tileset(
    video: &mut Video,
    sheet: &TileSheet,
    (shaft_shadow, display): (&mut Option<Box<[u16]>>, super::display::RoomDisplay),
) -> Option<()> {
    let encoded = planar_4bpp(sheet);
    let (source, trailing) = encoded.as_chunks::<2>();
    if !trailing.is_empty() {
        return None;
    }
    let start = index(Room(RoomTarget::Tileset));
    let vram = video
        .memory
        .vram
        .get_mut(start..start.checked_add(source.len())?)?;
    let shadow = source
        .get(room_region(RoomRegion::ShaftBg2Staging))
        .map(|words| words.iter().copied().map(u16::from_le_bytes).collect());
    display.stage(|| {
        for (word, &pair) in vram.iter_mut().zip(source) {
            *word = u16::from_le_bytes(pair);
        }
    });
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
    (source, display): (&[u8], super::display::RoomDisplay),
) -> Option<()> {
    let available = u16::try_from(source.len()).ok()?;
    transfer
        .advance_with_display(
            &mut video.memory.vram,
            source,
            (TransferPosition::BetweenReads(available), display),
        )
        .ok()?;
    transfer
        .retire_with_display(&mut video.memory.vram, display)
        .ok()?;
    Some(())
}

pub(crate) mod shaft;

pub(crate) fn platform(video: &mut Video, start: VramWord, tiles: [u8; 4]) -> Option<()> {
    let words = video
        .memory
        .vram
        .get_mut(usize::from(start.0)..)
        .and_then(<[_]>::first_chunk_mut::<4>)?;
    for (word, tile) in words.iter_mut().zip(tiles) {
        *word = (*word & 0xff00) | u16::from(tile);
    }
    Some(())
}
