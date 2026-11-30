use types::{Area, BossKind, DoorId, Event, LocationId, StationId, WholeEnergy};

use crate::inventory::Pickup;
use crate::places::MapStatus;
use crate::progress::{Count, Progress};
use crate::rules::Rules;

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
    /// Records every report in order and returns the last refill requested of Health.
    pub fn apply(&mut self, rules: &Rules, reports: &[Report]) -> Asked {
        let mut asked = Asked::Nothing;
        for &report in reports {
            if let Some(capacity) = self.record(rules, report) {
                asked = Asked::FillEnergy(capacity);
            }
        }
        asked
    }

    fn record(&mut self, rules: &Rules, report: Report) -> Option<WholeEnergy> {
        match report {
            Report::Happened(event) => self.events[event] = true,
            Report::ZebetiteDestroyed => self.zebetites = self.zebetites.destroyed_one(),
            Report::Defeated { boss, area } => self.defeated[area][boss] = true,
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
                self.stations[area].insert(station);
            }
            Report::ItemsPlaced(count) => self.items_placed += count,
        }
        None
    }
}
