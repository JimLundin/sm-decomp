use data::assets::countdown::Figures;
use hud::CountdownPicture;
use render::budget::{Rules, SlotsUsed};
use rooms::doors::PassagePublication;
use serde::{Deserialize, Serialize};

use super::Fault;
use crate::exact::encode::sprites::{ClockSprite, clock};
use crate::production::hud::countdown_art;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ClockPicture {
    pub prepared: Vec<ClockSprite>,
    pub published: Vec<ClockSprite>,
}

impl ClockPicture {
    pub(super) fn draw(
        figures: &Figures,
        picture: CountdownPicture,
    ) -> Result<Option<Vec<ClockSprite>>, Fault> {
        let contribution = picture
            .sprite_contribution(|| countdown_art(figures), Rules::REFERENCE, SlotsUsed::NONE)
            .map_err(|_| Fault::Hud)?;
        clock(contribution).map_err(|_| Fault::Hud)
    }

    pub(super) fn install(
        &mut self,
        drawn: Option<Vec<ClockSprite>>,
        publication: PassagePublication,
    ) {
        if let Some(prepared) = drawn {
            self.prepared = prepared;
        }
        if publication.should_publish() {
            self.publish();
        }
    }

    #[cfg(test)]
    fn prepare(&mut self, figures: &Figures, picture: CountdownPicture) -> Result<(), Fault> {
        let drawn = Self::draw(figures, picture)?;
        self.install(drawn, PassagePublication::Held);
        Ok(())
    }

    fn publish(&mut self) {
        self.published.clone_from(&self.prepared);
    }
}

#[cfg(test)]
mod tests;
