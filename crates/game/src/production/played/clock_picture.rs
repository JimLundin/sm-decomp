use data::assets::countdown::Figures;
use hud::CountdownPicture;
use rooms::doors::PassagePublication;
use serde::{Deserialize, Serialize};

use super::passage::Timing;
use crate::production::hud::CountdownFigures;
use crate::state::video::NmiBatch;

type ClockSprite = [u8; 5];

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ClockPicture {
    pub prepared: Vec<ClockSprite>,
    pub published: Vec<ClockSprite>,
}

impl ClockPicture {
    pub(super) fn play(
        &self,
        figures: &Figures,
        picture: CountdownPicture,
        timing: &Timing,
    ) -> Option<Self> {
        let mut drawn = self.clone();
        drawn.prepare(figures, picture)?;
        if matches!(timing.publishes, PassagePublication::Publishes) {
            drawn.publish();
        }
        Some(drawn)
    }

    pub(super) fn prepare(&mut self, figures: &Figures, picture: CountdownPicture) -> Option<()> {
        if picture == CountdownPicture::Kept {
            return Some(());
        }
        let drawn = CountdownFigures::new(figures).ok()?.sprites(picture);
        let Some((draw, sprites)) = drawn else {
            self.prepared.clear();
            return Some(());
        };
        let mut batch = NmiBatch::default();
        batch.draw_counted(draw, &sprites).ok()?;
        self.prepared = timer_sprites(&batch).take(sprites.pieces.len()).collect();
        Some(())
    }

    pub(super) fn publish(&mut self) {
        self.published.clone_from(&self.prepared);
    }
}

fn timer_sprites(batch: &NmiBatch) -> impl Iterator<Item = ClockSprite> + '_ {
    batch
        .oam
        .low
        .as_chunks::<4>()
        .0
        .iter()
        .zip(batch.oam.high)
        .flat_map(|(entries, bits)| {
            entries.iter().enumerate().map(move |(i, entry)| {
                let high = (bits >> i.wrapping_mul(2)) & 3;
                [entry.x, entry.y, entry.tile, entry.attributes, high]
            })
        })
}

#[cfg(test)]
mod tests;
