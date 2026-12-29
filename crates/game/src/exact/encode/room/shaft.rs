use super::super::display::RoomDisplay;
use crate::exact::art::{TILE_WORDS, VideoFault, cell_word, planar_words};
use crate::exact::vram_map::{RoomRegion, RoomTarget, VideoLayout::Room, place, room_region};
use crate::state::video::{NmiBatch, Video, VramStep, VramTransfer};
use data::assets::art::{Cell, SheetLayout, TileSheet};
use data::assets::{landing_site::BEAM_LAYOUT, shaft::OVERLAY_LAYOUT};

const EFFECTS_SHADOW_WORD: u16 = 0x184e;
const BACKGROUND_SHADOW_WORD: u16 = 0x0338;

fn object_words(sheet: &TileSheet, layout: SheetLayout) -> Option<Vec<u16>> {
    if layout.can_accept(sheet) {
        Some(planar_words(sheet))
    } else {
        None
    }
}

fn overlay_layout(destination_words: usize) -> Option<SheetLayout> {
    if OVERLAY_LAYOUT.count().checked_mul(TILE_WORDS)? == destination_words {
        Some(OVERLAY_LAYOUT)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ObjectUpload {
    Beam,
    ShaftOverlay,
}

impl ObjectUpload {
    const fn target(self) -> RoomTarget {
        match self {
            Self::Beam => RoomTarget::BeamTiles,
            Self::ShaftOverlay => RoomTarget::ShaftOverlay,
        }
    }

    fn layout(self) -> Option<SheetLayout> {
        match self {
            Self::Beam => Some(BEAM_LAYOUT),
            Self::ShaftOverlay => overlay_layout(room_region(RoomRegion::ShaftOverlay).len()),
        }
    }
}

pub(crate) fn queue_objects(
    batch: &mut NmiBatch,
    upload: ObjectUpload,
    sheet: &TileSheet,
) -> Result<(), VideoFault> {
    let words = upload
        .layout()
        .and_then(|layout| object_words(sheet, layout))
        .ok_or(VideoFault::ArtRejected)?;
    batch.vram.push(VramTransfer {
        to: place(Room(upload.target())),
        step: VramStep::Row,
        words,
    });
    Ok(())
}

pub(crate) fn install_overlay(
    video: &mut Video,
    sheet: &TileSheet,
    display: RoomDisplay,
) -> Result<(), VideoFault> {
    let span = room_region(RoomRegion::ShaftOverlay);
    let encoded = overlay_layout(span.len())
        .and_then(|layout| object_words(sheet, layout))
        .ok_or(VideoFault::ArtRejected)?;
    let words = video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(span)
        .ok_or(VideoFault::OutsideVram)?;
    if matches!(display, RoomDisplay::Encode) {
        words.copy_from_slice(&encoded);
    }
    Ok(())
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

    pub fn install_background(
        self,
        video: &mut Video,
        effects: &[Cell],
        display: RoomDisplay,
    ) -> Result<(), VideoFault> {
        let Some(write) = self.background_write() else {
            return Ok(());
        };
        let span = room_region(write.region);
        if matches!(write.operation, BackgroundOperation::Effects) && effects.len() != span.len() {
            Err(VideoFault::ArtRejected)
        } else {
            let words = video
                .memory
                .vram
                .as_mut_slice()
                .get_mut(span)
                .ok_or(VideoFault::OutsideVram)?;
            write.install(words, effects, display);
            Ok(())
        }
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

impl BackgroundWrite {
    fn install(&self, words: &mut [u16], effects: &[Cell], display: RoomDisplay) {
        match (display, &self.operation) {
            (RoomDisplay::Encode, BackgroundOperation::Fill) => words.fill(self.shadow_word),
            (RoomDisplay::Encode, BackgroundOperation::Effects) => install_effects(words, effects),
            (RoomDisplay::Discard, _) => {}
        }
    }
}

enum BackgroundOperation {
    Fill,
    Effects,
}

fn install_effects(words: &mut [u16], effects: &[Cell]) {
    let cells: Vec<u16> = effects
        .iter()
        .take(words.len())
        .map(|&cell| cell_word(cell))
        .collect();
    words
        .get_mut(..cells.len())
        .unwrap_or_default()
        .copy_from_slice(&cells);
}
