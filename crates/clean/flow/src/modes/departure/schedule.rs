use crate::modes::departure::cut::{SceneObservation, StationObservation, StationStage};
use crate::modes::departure::display::StationDisplay;
use crate::modes::departure::state::{DepartureScene, DepartureState, StationCuts};
use scenes::zebes::HandOn;
use types::NamedStart;

const CARRIED_DESTINATION: NamedStart = NamedStart::LandingSite;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutOwner {
    Station,
    Flight,
    Nobody,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Taker<Health, Sprites> {
    Station {
        cuts: StationCuts,
        stage: StationStage,
    },
    FlightStarts(HandOn<Health, Sprites>),
    Flight(NamedStart),
    Refused,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledCut<Health, Sprites> {
    pub(crate) taker: Taker<Health, Sprites>,
}

impl<Health, Sprites> ScheduledCut<Health, Sprites> {
    #[must_use]
    pub const fn owner(&self) -> CutOwner {
        match self.taker {
            Taker::Station { .. } => CutOwner::Station,
            Taker::FlightStarts(_) | Taker::Flight(_) => CutOwner::Flight,
            Taker::Refused => CutOwner::Nobody,
        }
    }

    #[must_use]
    pub const fn station_display(&self) -> Option<StationDisplay> {
        match self.taker {
            Taker::Station { stage, .. } => Some(StationDisplay::of_station(stage)),
            Taker::FlightStarts(_) => Some(StationDisplay::FLIGHT_OPENS),
            Taker::Refused => Some(StationDisplay::UNCHANGED),
            Taker::Flight(_) => None,
        }
    }

    #[must_use]
    pub const fn flight_entry(&self) -> Option<&HandOn<Health, Sprites>> {
        match &self.taker {
            Taker::FlightStarts(hands_on) => Some(hands_on),
            Taker::Station { .. } | Taker::Flight(_) | Taker::Refused => None,
        }
    }
}

pub fn schedule_scene_cut<Health, Sprites>(
    state: &DepartureState,
    observed: SceneObservation<Health, Sprites>,
) -> ScheduledCut<Health, Sprites> {
    let taker = match (state.scene, observed) {
        (DepartureScene::Station(cuts), SceneObservation::Station(station)) => {
            station_observed(cuts, station)
        }
        (DepartureScene::Flight(destination), _) => Taker::Flight(destination),
        (DepartureScene::Station(_), SceneObservation::Flight)
        | (DepartureScene::Loading { .. }, _) => Taker::Refused,
    };
    ScheduledCut { taker }
}

fn station_observed<Health, Sprites>(
    cuts: StationCuts,
    station: StationObservation<Health, Sprites>,
) -> Taker<Health, Sprites> {
    match station {
        StationObservation::Stage(stage) => Taker::Station { cuts, stage },
        StationObservation::HandOnPending(
            hands_on @ HandOn {
                destination: CARRIED_DESTINATION,
                ..
            },
        ) => Taker::FlightStarts(hands_on),
        StationObservation::HandOnPending(_) => Taker::Refused,
    }
}
