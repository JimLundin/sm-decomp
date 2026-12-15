use crate::state::video::{NmiBatch, VramSource, VramStep, VramTransfer, VramWord};
use data::assets::ridley_ribs::Strips;

pub fn queue(batch: &mut NmiBatch, strips: &Strips) {
    let destinations = [VramWord(0x7220), VramWord(0x7320)];
    batch.vram.extend(
        destinations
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
