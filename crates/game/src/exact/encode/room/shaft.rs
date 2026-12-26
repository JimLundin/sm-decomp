use crate::exact::art::{TILE_WORDS, cell_word, planar_words};
use crate::exact::vram_map::{RoomRegion, RoomTarget, VideoLayout::Room, place, room_region};
use crate::state::video::{NmiBatch, Video, VramStep, VramTransfer};
use data::assets::art::{Cell, SheetLayout, TileSheet};
use data::assets::{landing_site::BEAM_LAYOUT, shaft::OVERLAY_LAYOUT};

const EFFECTS_SHADOW_WORD: u16 = 0x184e;
const BACKGROUND_SHADOW_WORD: u16 = 0x0338;

fn object_words(sheet: &TileSheet, layout: SheetLayout) -> Option<Vec<u16>> {
    if layout.accepts(sheet) {
        Some(planar_words(sheet).collect())
    } else {
        None
    }
}

fn overlay_words(sheet: &TileSheet, destination_words: usize) -> Option<Vec<u16>> {
    if OVERLAY_LAYOUT.count().checked_mul(TILE_WORDS)? == destination_words {
        object_words(sheet, OVERLAY_LAYOUT)
    } else {
        None
    }
}

pub(crate) fn queue_beam(batch: &mut NmiBatch, sheet: &TileSheet) -> Option<()> {
    let words = object_words(sheet, BEAM_LAYOUT)?;
    queue_objects(batch, RoomTarget::BeamTiles, words);
    Some(())
}

pub(crate) fn queue_overlay(batch: &mut NmiBatch, sheet: &TileSheet) -> Option<()> {
    let span = room_region(RoomRegion::ShaftOverlay);
    let words = overlay_words(sheet, span.len())?;
    queue_objects(batch, RoomTarget::ShaftOverlay, words);
    Some(())
}

fn queue_objects(batch: &mut NmiBatch, target: RoomTarget, words: Vec<u16>) {
    batch.vram.push(VramTransfer {
        to: place(Room(target)),
        step: VramStep::Row,
        words,
    });
}

pub(crate) fn install_overlay(
    video: &mut Video,
    sheet: &TileSheet,
    display: super::super::display::RoomDisplay,
) -> Option<()> {
    let span = room_region(RoomRegion::ShaftOverlay);
    let encoded = overlay_words(sheet, span.len())?;
    let words = video.memory.vram.as_mut_slice().get_mut(span)?;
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
        match self.background_write() {
            None => None,
            Some(write) => Some(write.shadow_word),
        }
    }

    #[must_use]
    pub fn install_background(
        self,
        video: &mut Video,
        effects: &[Cell],
        display: super::super::display::RoomDisplay,
    ) -> Option<()> {
        let Some(write) = self.background_write() else {
            return Some(());
        };
        let span = room_region(write.region);
        if matches!(write.operation, BackgroundOperation::Effects) && effects.len() != span.len() {
            return None;
        }
        let words = video.memory.vram.as_mut_slice().get_mut(span)?;
        display.stage(|| match write.operation {
            BackgroundOperation::Fill => words.fill(write.shadow_word),
            BackgroundOperation::Effects => install_effects(words, effects),
        });
        Some(())
    }

    const fn background_write(self) -> Option<BackgroundWrite> {
        match self {
            Self::Pending => None,
            Self::EffectsPrepared => Some(BackgroundWrite {
                region: RoomRegion::EffectsPreparation,
                operation: BackgroundOperation::Fill,
                shadow_word: EFFECTS_SHADOW_WORD,
            }),
            Self::EffectsTransferred => Some(BackgroundWrite {
                region: RoomRegion::EffectsTransfer,
                operation: BackgroundOperation::Effects,
                shadow_word: EFFECTS_SHADOW_WORD,
            }),
            Self::BackgroundTransferred => Some(BackgroundWrite {
                region: RoomRegion::ShaftBackground,
                operation: BackgroundOperation::Fill,
                shadow_word: BACKGROUND_SHADOW_WORD,
            }),
        }
    }
}

struct BackgroundWrite {
    region: RoomRegion,
    operation: BackgroundOperation,
    shadow_word: u16,
}

enum BackgroundOperation {
    Fill,
    Effects,
}

fn install_effects(words: &mut [u16], effects: &[Cell]) {
    for (word, &cell) in words.iter_mut().zip(effects) {
        *word = cell_word(cell);
    }
}
