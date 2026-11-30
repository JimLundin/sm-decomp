//! The VRAM write queue's tilemap uploads: each tile write as the original's queued transfers.
//!
//! The overlay's rows (the HUD's) go up as one upload read from the HUD's tilemap buffer, which
//! holds the overlay from its second row.
//!
//! The lines of blocks the camera brings into view stream in apart from the queue, through the
//! layers' column and row buffers ([`expose`], [`commit_exposures`]).

use data::dma::{BusAddress, HUD_TILEMAP_BUFFER};

use crate::intent::{OverlayRows, TileWrite};
use crate::state::video::{NmiBatch, VramSource, VramStep, VramTransfer, VramWord};

mod exposure;

pub use exposure::{commit_exposures, expose};

/// BG1's tilemap in VRAM, two 32x32 screens side by side.
pub const BG1_TILEMAP: VramWord = VramWord(0x5000);
/// The overlay's tilemap in VRAM: BG3's above the playfield, 32 cells across.
const OVERLAY_TILEMAP: VramWord = VramWord(0x5800);
/// The overlay's row the HUD's tilemap buffer starts with.
const HUD_BUFFER_ROW: u16 = 1;
/// The words in a tilemap row.
const ROW_WORDS: u16 = 0x0020;
/// Bytes in a word.
const WORD_BYTES: u16 = 2;

/// The VRAM write queue as a pass's tile writes fill it.
#[derive(Debug)]
pub struct TileQueue<'a> {
    /// The batch whose queue the next NMI makes.
    batch: &'a mut NmiBatch,
}

impl<'a> TileQueue<'a> {
    /// A pass's writes.
    pub const fn new(batch: &'a mut NmiBatch) -> Self {
        Self { batch }
    }

    /// Queue `write` where the original queued it.
    pub fn write(&mut self, write: &TileWrite) {
        match write {
            TileWrite::Overlay(rows) => self.overlay(rows),
        }
    }

    /// Queue an upload of `words`, read from `source`, along the tilemap row at `to`.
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

    /// The overlay's rows from `row`, as one upload.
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

/// Where the overlay's row `row` starts in VRAM.
const fn overlay_row(row: u16) -> VramWord {
    VramWord(OVERLAY_TILEMAP.0.wrapping_add(row.wrapping_mul(ROW_WORDS)))
}

#[cfg(test)]
mod tests;
