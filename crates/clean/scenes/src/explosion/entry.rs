use core::num;

use crate::blackout::FinishedPasses;
use crate::explosion::state::ExplosionState;
use crate::zebes::content::SubtitleChoice;
use render::Palette;
use render::colour_effects::ColourEffectsState;
use rooms::NamedStart;
use serde::{Deserialize, Serialize};

const ADMITTED_DESTINATION: NamedStart = NamedStart::LandingSite;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandOn<Health, Sprites> {
    pub finished: FinishedPasses,
    pub health: Health,
    pub subtitles: SubtitleChoice,
    pub palette: Box<Palette>,
    pub sprites: Sprites,
    pub destination: NamedStart,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationState<Health, Sprites> {
    pub scene: ExplosionState,
    pub carried: HandOn<Health, Sprites>,
    pub places: ColourEffectsState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmissionRefused<Health, Sprites> {
    pub hand_on: HandOn<Health, Sprites>,
    pub places: num::NonZeroU8,
}

impl<Health, Sprites> HandOn<Health, Sprites> {
    pub fn admit(
        self,
        places: num::NonZeroU8,
    ) -> Result<StationState<Health, Sprites>, Box<AdmissionRefused<Health, Sprites>>> {
        if self.destination != ADMITTED_DESTINATION {
            return Err(Box::new(AdmissionRefused {
                hand_on: self,
                places,
            }));
        }
        Ok(StationState {
            scene: ExplosionState::begun(),
            carried: self,
            places: ColourEffectsState::all_free(places),
        })
    }
}
