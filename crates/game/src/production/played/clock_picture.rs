use data::assets::countdown::Figures;
use hud::CountdownPicture;
use render::OwnerSets;
use render::budget::{Rules, SlotsUsed};
use render::sprite::SpriteFrameInputs;
#[cfg(test)]
use rooms::doors::PassagePublication;
use serde::{Deserialize, Serialize};

use super::Fault;
use crate::exact::encode::sprites::planned_clock;
use crate::production::hud::countdown_art;
use crate::production::sprite_budget::Refusal;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockPiece {
    pub place: render::sprite::SpriteDecodedPlace,
    pub mode: render::budget::Placing,
    pub look: render::sprite::SpriteLook,
}

pub type ClockPicture = crate::exact::encode::staged::Staged<Vec<ClockPiece>, Vec<ClockPiece>>;

impl ClockPicture {
    pub(super) fn draw(
        figures: &Figures,
        picture: CountdownPicture,
        sets: &OwnerSets,
        rules: Rules,
    ) -> Result<Option<Vec<ClockPiece>>, Fault> {
        let contribution = picture
            .sprite_contribution(
                || countdown_art(figures),
                SpriteFrameInputs { rules, sets },
                SlotsUsed::NONE,
            )
            .map_err(|why| {
                why.missing_owner()
                    .map(Refusal::NoOwnerSet)
                    .map(Fault::Sprites)
                    .unwrap_or(Fault::Hud)
            })?;
        planned_clock(contribution).map_err(Fault::Sprites)
    }

    #[cfg(test)]
    fn prepare(&mut self, figures: &Figures, picture: CountdownPicture) -> Result<(), Fault> {
        let drawn = Self::draw(
            figures,
            picture,
            &data::assets::actors::BASE_COLOURS,
            Rules::REFERENCE,
        )?;
        self.install(drawn, PassagePublication::Held);
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests;
