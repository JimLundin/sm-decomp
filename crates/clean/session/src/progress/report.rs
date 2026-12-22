use types::{Area, BossKind, Event, StationId, WholeEnergy};

use crate::progress::inventory::Pickup;
use crate::progress::places::{DoorId, LocationId, MapStatus};
use crate::progress::rules::Rules;
use crate::progress::state::{Count, Progress};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    Happened(Event),
    ZebetiteDestroyed,
    Defeated {
        boss: BossKind,
        area: Area,
    },
    Taken {
        pickup: Pickup,
        location: Option<LocationId>,
    },
    DoorOpened(Option<DoorId>),
    MapStation(Area),
    MapOnArrival(Area),
    LeftArea(Area),
    Saved {
        area: Area,
        station: StationId,
    },
    ItemsPlaced(Count),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Nothing,
    FillEnergy(WholeEnergy),
}

impl Progress {
    pub fn apply(&mut self, rules: &Rules, reports: &[Report]) -> Asked {
        let mut asked = Asked::Nothing;
        let requested = reports
            .iter()
            .filter_map(|&report| self.record(rules, report));
        for capacity in requested {
            asked = Asked::FillEnergy(capacity);
        }
        asked
    }

    fn record(&mut self, rules: &Rules, report: Report) -> Option<WholeEnergy> {
        match report {
            Report::Happened(event) => self.events.insert(event),
            Report::ZebetiteDestroyed => self.zebetites = self.zebetites.destroyed_one(),
            Report::Defeated { boss, area } => self.defeated[area].insert(boss),
            Report::Taken { pickup, location } => {
                self.emptied.remember(location);
                return self.inventory.take(pickup, &rules.switches_off);
            }
            Report::DoorOpened(door) => self.opened.remember(door),
            Report::MapStation(area) => self.maps[area] = MapStatus::Downloaded,
            Report::MapOnArrival(entered) if self.maps[entered] != MapStatus::Downloaded => {
                self.maps[entered] = MapStatus::OnArrival;
            }
            Report::LeftArea(left) if self.maps[left] == MapStatus::OnArrival => {
                self.maps[left] = MapStatus::Downloaded;
            }
            Report::MapOnArrival(_) | Report::LeftArea(_) => {}
            Report::Saved { area, station } => {
                let _ = self.stations[area].insert(station);
            }
            Report::ItemsPlaced(count) => self.items_placed += count,
        }
        None
    }
}
