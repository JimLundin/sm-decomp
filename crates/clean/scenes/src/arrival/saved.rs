use hud::Countdown;
use render::Palette;
use render::light::ScreenLight;
use save_files::{SavedStart, file_begins};
use serde::{Deserialize, Serialize};
use types::NamedStart;
use types::options::FileBegins;
use types::{Area, StationId};

use crate::arrival::new_game::{NewGameBegun, NewGameStart, a_new_game_begins};
use crate::arrival::start::Start;
use crate::arrival::state::ArrivalState;
use crate::options::WayOut;

struct ArrivalRules {
    route: FileBegins,
    station: SavedArrivalStation,
    countdown: Countdown,
}

const CERES_ARRIVAL: ArrivalRules = ArrivalRules {
    route: FileBegins::CeresArrival,
    station: SavedArrivalStation {
        area: Area::Ceres,
        station: StationId(0),
        destination: NamedStart::StationStart,
    },
    countdown: Countdown::Dormant,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedArrivalStation {
    pub area: Area,
    pub station: StationId,
    pub destination: NamedStart,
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
        if report.file_begins() == Some(CERES_ARRIVAL.route) && pending.can_begin() {
            Ok(pending)
        } else {
            Err(pending.start)
        }
    }

    #[must_use]
    pub fn can_begin(&self) -> bool {
        self.light == ScreenLight::BLACK
            && file_begins(self.start.run.restart.destination) == Some(CERES_ARRIVAL.route)
    }

    pub fn begin(self, content: &Start, goal: Palette) -> Result<SavedArrivalBegun, Self> {
        if self.can_begin() {
            let at_the_station = Start {
                station: CERES_ARRIVAL.station.station,
                ..content.clone()
            };
            let NewGameBegun { state, start } =
                a_new_game_begins(self.light, goal, &at_the_station);
            Ok(SavedArrivalBegun {
                state,
                station: CERES_ARRIVAL.station,
                start,
                countdown: CERES_ARRIVAL.countdown,
                run: self.start,
            })
        } else {
            Err(self)
        }
    }
}
