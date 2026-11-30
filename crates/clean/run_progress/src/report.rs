use core::num::Wrapping;

use types::{Area, BossKind, DoorId, Event, LocationId, StationId};

use crate::inventory::{Count, Pickup};
use crate::places::MapStatus;
use crate::progress::Progress;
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

impl Progress {
    pub fn apply(&mut self, rules: &Rules, reports: &[Report]) {
        for &report in reports {
            self.record(rules, report);
        }
    }

    fn record(&mut self, rules: &Rules, report: Report) {
        match report {
            Report::Happened(event) => self.events[event] = true,
            Report::ZebetiteDestroyed => self.zebetites += Wrapping(1),
            Report::Defeated { boss, area } => self.defeated[area][boss] = true,
            Report::Taken { pickup, location } => {
                self.inventory.take(pickup, &rules.switches_off);
                self.emptied.remember(location);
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
    }
}
