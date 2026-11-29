//! Queue Ridley's ordinary ribs object strips in room drawing order.

use crate::state::video::{NmiBatch, VramSource, VramStep, VramTransfer, VramWord};
use data::assets::ridley_ribs::Strips;

/// Enqueue both rows for the next requested display upload.
pub fn queue(batch: &mut NmiBatch, strips: &Strips) {
    let destinations = [VramWord(0x7220), VramWord(0x7320)];
    for (to, strip) in destinations.into_iter().zip(strips) {
        batch.vram.push(VramTransfer {
            to,
            step: VramStep::Row,
            source: VramSource::Words {
                from: strip.source,
                words: strip.words.to_vec(),
            },
        });
    }
}

#[cfg(test)]
mod tests;
