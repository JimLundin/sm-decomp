use data::assets::countdown::Figures;
use hud::CountdownPicture;
use render::OwnerSets;
use render::budget::{Rules, SlotsUsed};
use render::sprite::SpriteFrameInputs;
use rooms::doors::PassagePublication;
use serde::{Deserialize, Serialize};

use super::Fault;
use crate::exact::encode::sprites::check_clock;
use crate::production::hud::countdown_art;
use crate::production::sprite_budget::Refusal;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockPiece {
    pub place: render::sprite::SpriteDecodedPlace,
    pub mode: render::budget::Placing,
    pub look: render::sprite::SpriteLook,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ClockPicture {
    pub prepared: Vec<ClockPiece>,
    pub published: Vec<ClockPiece>,
}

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
        match contribution {
            hud::CountdownContribution::Kept => Ok(None),
            hud::CountdownContribution::Absent => Ok(Some(Vec::new())),
            hud::CountdownContribution::Placed(plan) => {
                check_clock(&plan).map_err(Fault::Sprites)?;
                Ok(Some(
                    plan.writes
                        .into_iter()
                        .map(|piece| ClockPiece {
                            place: piece.decoded,
                            mode: piece.mode,
                            look: piece.look,
                        })
                        .collect(),
                ))
            }
        }
    }

    pub(super) fn install(
        &mut self,
        drawn: Option<Vec<ClockPiece>>,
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
        let drawn = Self::draw(
            figures,
            picture,
            &data::assets::actors::BASE_COLOURS,
            Rules::REFERENCE,
        )?;
        self.install(drawn, PassagePublication::Held);
        Ok(())
    }

    fn publish(&mut self) {
        self.published.clone_from(&self.prepared);
    }
}

#[cfg(test)]
pub(super) mod tests;
