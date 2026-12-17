use crate::exact::vram_map::{RoomTarget, VideoLayout::Room, place};
use data::dma::{BusAddress, HUD_TILEMAP_BUFFER};

use crate::intent::{OverlayRows, TileWrite};
use crate::state::video::{NmiBatch, VramSource, VramStep, VramTransfer, VramWord};

mod exposure;

pub use exposure::{commit_exposures, expose};

pub const BG1_TILEMAP: VramWord = place(Room(RoomTarget::Bg1Map));
const OVERLAY_TILEMAP: VramWord = place(Room(RoomTarget::OverlayMap));
const HUD_BUFFER_ROW: u16 = 1;
const ROW_WORDS: u16 = 0x0020;
const WORD_BYTES: u16 = 2;

#[derive(Debug)]
pub struct TileQueue<'a> {
    batch: &'a mut NmiBatch,
}

impl<'a> TileQueue<'a> {
    pub const fn new(batch: &'a mut NmiBatch) -> Self {
        Self { batch }
    }

    pub fn write(&mut self, write: &TileWrite) {
        match write {
            TileWrite::Overlay(rows) => self.overlay(rows),
        }
    }

    fn queue(&mut self, to: VramWord, source: BusAddress, words: impl Iterator<Item = u16>) {
        self.batch.vram.push(VramTransfer {
            to,
            step: VramStep::Row,
            source: VramSource::Words {
                from: source,
                words: words.collect(),
            },
        });
    }

    fn overlay(&mut self, &OverlayRows { row, ref cells }: &OverlayRows) {
        let to = overlay_row(row);
        let source = HUD_TILEMAP_BUFFER.advanced(
            row.wrapping_sub(HUD_BUFFER_ROW)
                .wrapping_mul(ROW_WORDS)
                .wrapping_mul(WORD_BYTES),
        );
        self.queue(
            to,
            source,
            cells.iter().copied().map(crate::exact::art::cell_word),
        );
    }
}

const fn overlay_row(row: u16) -> VramWord {
    VramWord(OVERLAY_TILEMAP.0.wrapping_add(row.wrapping_mul(ROW_WORDS)))
}

#[cfg(test)]
mod tests;
