use crate::exact::vram_map::RIDLEY_RIBS;
use crate::state::video::{NmiBatch, VramSource, VramStep, VramTransfer};
use data::assets::ridley_ribs::Strips;

pub fn queue(batch: &mut NmiBatch, strips: &Strips) {
    batch.vram.extend(
        RIDLEY_RIBS
            .into_iter()
            .zip(strips)
            .map(|(to, strip)| VramTransfer {
                to,
                step: VramStep::Row,
                source: VramSource::Words {
                    from: strip.source,
                    words: strip.words.to_vec(),
                },
            }),
    );
}

#[cfg(test)]
mod tests;
