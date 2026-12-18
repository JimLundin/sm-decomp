use data::assets::countdown::Figures;
use hud::CountdownPicture;
use render::budget::{Rules, SlotsUsed};
use rooms::doors::PassagePublication;
use serde::{Deserialize, Serialize};

use super::passage::Timing;
use crate::exact::encode::sprites::{ClockSprite, clock};
use crate::production::hud::countdown_art;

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
        timing: Timing,
    ) -> Option<Self> {
        let mut drawn = self.clone();
        drawn.prepare(figures, picture)?;
        if matches!(timing.publishes, PassagePublication::Publishes) {
            drawn.publish();
        }
        Some(drawn)
    }

    pub(super) fn prepare(&mut self, figures: &Figures, picture: CountdownPicture) -> Option<()> {
        let contribution = picture
            .sprite_contribution(|| countdown_art(figures), Rules::REFERENCE, SlotsUsed::NONE)
            .ok()?;
        if let Some(prepared) = clock(contribution).ok()? {
            self.prepared = prepared;
        }
        Some(())
    }

    pub(super) fn publish(&mut self) {
        self.published.clone_from(&self.prepared);
    }
}

#[cfg(test)]
mod tests;
