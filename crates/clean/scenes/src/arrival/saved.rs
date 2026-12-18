use hud::Countdown;
use render::Palette;
use render::light::ScreenLight;
use rooms::{NamedStart, RoomLoadRequest};
use save_files::{SavedStart, file_begins};
use serde::{Deserialize, Serialize};
use types::options::FileBegins;
use types::{Area, StationId};

use crate::arrival::new_game::{NewGameStart, a_new_game_begins};
use crate::arrival::start::Start;
use crate::arrival::state::ArrivalState;
use crate::options::WayOut;

const SAVED_ARRIVAL_ROUTE: FileBegins = FileBegins::CeresArrival;

const SAVED_ARRIVAL_STATION: SavedArrivalStation = SavedArrivalStation {
    area: Area::Ceres,
    station: StationId(0),
    load: RoomLoadRequest::Named(NamedStart::StationStart),
};

const COUNTDOWN_AT_THE_SAVED_ARRIVAL: Countdown = Countdown::Dormant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedArrivalStation {
    pub area: Area,
    pub station: StationId,
    pub load: RoomLoadRequest,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedArrival {
    pub start: SavedStart,
    pub light: ScreenLight,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SavedArrivalBegun {
    pub state: ArrivalState,
    pub station: SavedArrivalStation,
    pub start: NewGameStart,
    pub countdown: Countdown,
    pub run: SavedStart,
}

impl SavedArrival {
    pub fn released(
        report: WayOut,
        start: SavedStart,
        light: ScreenLight,
    ) -> Result<Self, SavedStart> {
        let pending = Self { start, light };
        if report.file_begins() == Some(SAVED_ARRIVAL_ROUTE) && pending.can_begin() {
            Ok(pending)
        } else {
            Err(pending.start)
        }
    }

    #[must_use]
    pub fn can_begin(&self) -> bool {
        self.light == ScreenLight::BLACK
            && file_begins(self.start.run.restart.destination) == Some(SAVED_ARRIVAL_ROUTE)
    }

    pub fn begin(self, content: &Start, goal: Palette) -> Result<SavedArrivalBegun, Self> {
        if !self.can_begin() {
            return Err(self);
        }
        let at_the_station = Start {
            station: SAVED_ARRIVAL_STATION.station,
            ..content.clone()
        };
        let (state, start) = a_new_game_begins(self.light, goal, &at_the_station);
        Ok(SavedArrivalBegun {
            state,
            station: SAVED_ARRIVAL_STATION,
            start,
            countdown: COUNTDOWN_AT_THE_SAVED_ARRIVAL,
            run: self.start,
        })
    }
}
