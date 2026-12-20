use enum_map::EnumMap;
use serde::{Deserialize, Serialize};

use super::report::ExplosionRefusal;
use crate::blackout::FinishedPasses;
use crate::explosion::entry::StationState;
use crate::explosion::state::{BurstGroup, BurstTrack, DarkFrames, ExplosionStage};
use crate::zebes::HandOn;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StationStage {
    Dark,
    Setup,
    Running,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StationObservation<Health, Sprites> {
    Stage(StationStage),
    HandOnPending(HandOn<Health, Sprites>),
}

impl<Health: Clone, Sprites: Clone> StationState<Health, Sprites> {
    pub fn observe(
        &self,
        finished: FinishedPasses,
        tracks: Option<&EnumMap<BurstGroup, BurstTrack>>,
    ) -> Result<StationObservation<Health, Sprites>, ExplosionRefusal> {
        self.validate_bursts(tracks)?;
        Ok(match self.scene.stage {
            ExplosionStage::Pending(dark) => StationObservation::Stage(opening(dark)),
            ExplosionStage::WaitingForMusic
            | ExplosionStage::Revealing
            | ExplosionStage::Station
            | ExplosionStage::Departing
            | ExplosionStage::Holding(_)
            | ExplosionStage::Dimming => StationObservation::Stage(StationStage::Running),
            ExplosionStage::Complete => {
                StationObservation::HandOnPending(self.flight_hand_on(finished))
            }
        })
    }

    fn flight_hand_on(&self, finished: FinishedPasses) -> HandOn<Health, Sprites> {
        let carried = &self.carried;
        HandOn {
            finished,
            health: carried.health.clone(),
            subtitles: carried.subtitles,
            palette: carried.palette.clone(),
            sprites: carried.sprites.clone(),
            places: self.places.clone(),
            destination: carried.destination,
        }
    }
}

const fn opening(dark: DarkFrames) -> StationStage {
    match dark.one_fewer() {
        Some(_) => StationStage::Dark,
        None => StationStage::Setup,
    }
}
