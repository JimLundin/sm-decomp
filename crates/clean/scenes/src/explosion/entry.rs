use core::num;

use super::bursts;
use super::report::ExplosionRefusal;
use crate::explosion::state::{BurstGroup, BurstTrack, ExplosionState};
use crate::zebes::content::SubtitleChoice;
use enum_map::EnumMap;
use render::Palette;
use render::colour_effects::ColourEffectsState;
use serde::{Deserialize, Serialize};
use types::NamedStart;

const ADMITTED_DESTINATION: NamedStart = NamedStart::LandingSite;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandOn<Health, Sprites> {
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

impl<Health, Sprites> StationState<Health, Sprites> {
    pub(crate) fn advance_scene(&mut self, next: ExplosionState) {
        self.scene = next;
    }

    pub fn validate_bursts(
        &self,
        tracks: Option<&EnumMap<BurstGroup, BurstTrack>>,
    ) -> Result<(), ExplosionRefusal> {
        bursts::validate(&self.scene.bursts, tracks)
    }
}

impl<Health, Sprites> HandOn<Health, Sprites> {
    pub fn show_sprites(&mut self, sprites: Sprites) {
        self.sprites = sprites;
    }

    pub fn admit(
        self,
        places: num::NonZeroU8,
    ) -> Result<StationState<Health, Sprites>, Box<AdmissionRefused<Health, Sprites>>> {
        if self.destination == ADMITTED_DESTINATION {
            Ok(StationState {
                scene: ExplosionState::begun(),
                carried: self,
                places: ColourEffectsState::all_free(places),
            })
        } else {
            Err(Box::new(AdmissionRefused {
                hand_on: self,
                places,
            }))
        }
    }
}
