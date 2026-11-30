use data::assets::countdown::Figures;
use interface_hud::CountdownPicture;
use serde::{Deserialize, Serialize};

use crate::production::hud::CountdownFigures;
use crate::state::video::NmiBatch;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ClockPicture {
    pub prepared: Vec<[u8; 5]>,
    pub published: Vec<[u8; 5]>,
}

impl ClockPicture {
    pub(super) fn play(
        &self,
        figures: &Figures,
        picture: CountdownPicture,
        publishes: bool,
    ) -> Option<Self> {
        let mut drawn = self.clone();
        drawn.prepare(figures, picture)?;
        if publishes {
            drawn.publish();
        }
        Some(drawn)
    }

    pub(super) fn prepare(&mut self, figures: &Figures, picture: CountdownPicture) -> Option<()> {
        if picture == CountdownPicture::Kept {
            return Some(());
        }
        let drawn = CountdownFigures::new(figures).ok()?.sprites(picture);
        self.prepared = match drawn {
            Some((draw, sprites)) => {
                let mut batch = NmiBatch::default();
                batch.draw_counted(draw, &sprites).ok()?;
                batch
                    .oam
                    .low
                    .iter()
                    .take(sprites.pieces.len())
                    .enumerate()
                    .map(|(i, entry)| {
                        let high = (batch.oam.high.get(i / 4).copied().unwrap_or_default()
                            >> (i % 4).wrapping_mul(2))
                            & 3;
                        [entry.x, entry.y, entry.tile, entry.attributes, high]
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        Some(())
    }

    pub(super) fn passage(
        &self,
        figures: &Figures,
        picture: CountdownPicture,
        timing: &super::Passing,
    ) -> Option<Self> {
        let mut drawn = self.clone();
        drawn.prepare(figures, picture)?;
        if timing.publishes {
            drawn.publish();
        }
        Some(drawn)
    }

    pub(super) fn publish(&mut self) {
        self.published.clone_from(&self.prepared);
    }
}

#[cfg(test)]
mod tests;
