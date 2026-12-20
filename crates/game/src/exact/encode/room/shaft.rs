use crate::exact::art::{TILE_WORDS, cell_word, planar_words};
use crate::exact::vram_map::{RoomRegion, RoomTarget, VideoLayout::Room, place, room_region};
use crate::state::video::{NmiBatch, VRAM_WORDS, Video, VramSource, VramStep, VramTransfer};
use data::assets::art::{Cell, TileSheet};
use data::dma::{BEAM_TILE_SOURCE, BusAddress, SHAFT_OVERLAY_TILE_SOURCE};

const BEAM_WORDS: usize = 0x80;

fn object_words(sheet: &TileSheet, words: usize) -> Option<Vec<u16>> {
    if sheet.0.len().checked_mul(TILE_WORDS)? != words || !sheet.fits_4bpp() {
        return None;
    }
    Some(planar_words(sheet).collect())
}

pub(crate) fn queue_beam(batch: &mut NmiBatch, sheet: &TileSheet) -> Option<()> {
    queue_objects(
        batch,
        sheet,
        (RoomTarget::BeamTiles, BEAM_TILE_SOURCE, BEAM_WORDS),
    )
}

pub(crate) fn queue_overlay(batch: &mut NmiBatch, sheet: &TileSheet) -> Option<()> {
    queue_objects(
        batch,
        sheet,
        (
            RoomTarget::ShaftOverlay,
            SHAFT_OVERLAY_TILE_SOURCE,
            room_region(RoomRegion::ShaftOverlay).len(),
        ),
    )
}

fn queue_objects(
    batch: &mut NmiBatch,
    sheet: &TileSheet,
    (target, from, count): (RoomTarget, BusAddress, usize),
) -> Option<()> {
    let words = object_words(sheet, count)?;
    batch.vram.push(VramTransfer {
        to: place(Room(target)),
        step: VramStep::Row,
        source: VramSource::Words { from, words },
    });
    Some(())
}

pub(crate) fn install_overlay(
    video: &mut Video,
    sheet: &TileSheet,
    display: super::super::display::RoomDisplay,
) -> Option<()> {
    if video.memory.vram.len() != VRAM_WORDS {
        return None;
    }
    let span = room_region(RoomRegion::ShaftOverlay);
    let encoded = object_words(sheet, span.len())?;
    let words = video.memory.vram.get_mut(span)?;
    display.stage(|| words.copy_from_slice(&encoded));
    Some(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ShaftBackground {
    #[default]
    Pending,
    EffectsPrepared,
    EffectsTransferred,
    BackgroundTransferred,
}

impl ShaftBackground {
    pub fn advance(&mut self, work: Self) {
        if work != Self::Pending {
            *self = work;
        }
    }

    #[must_use]
    pub const fn shadow_word(self) -> Option<u16> {
        match self {
            Self::Pending => None,
            Self::EffectsPrepared | Self::EffectsTransferred => Some(0x184e),
            Self::BackgroundTransferred => Some(0x0338),
        }
    }

    #[must_use]
    pub fn install_background(
        self,
        video: &mut Video,
        effects: &[Cell],
        display: super::super::display::RoomDisplay,
    ) -> Option<()> {
        let (span, fill) = match self {
            Self::Pending => return Some(()),
            Self::EffectsPrepared => (room_region(RoomRegion::EffectsPreparation), Some(0x184e)),
            Self::EffectsTransferred => (room_region(RoomRegion::EffectsTransfer), None),
            Self::BackgroundTransferred => (room_region(RoomRegion::ShaftBackground), Some(0x0338)),
        };
        if fill.is_none() && effects.len() != span.len() {
            return None;
        }
        let words = video.memory.vram.get_mut(span)?;
        display.stage(|| match fill {
            Some(fill) => words.fill(fill),
            None => install_effects(words, effects),
        });
        Some(())
    }
}

fn install_effects(words: &mut [u16], effects: &[Cell]) {
    for (word, &cell) in words.iter_mut().zip(effects) {
        *word = cell_word(cell);
    }
}
