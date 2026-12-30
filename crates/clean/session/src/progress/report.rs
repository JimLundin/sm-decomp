use enum_map::EnumMap;
use types::{Area, BossKind, Event, StationId, WholeEnergy};

use crate::progress::inventory::Pickup;
use crate::progress::places::{DoorId, LocationId, MapStatus};
use crate::progress::rules::Rules;
use crate::progress::state::Progress;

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
    ItemsPlaced(core::num::Wrapping<u16>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Nothing,
    FillEnergy(WholeEnergy),
}

impl Progress {
    pub fn apply(&mut self, rules: &Rules, reports: &[Report]) -> Asked {
        match reports
            .iter()
            .filter_map(|&report| self.record(rules, report))
            .last()
        {
            Some(capacity) => Asked::FillEnergy(capacity),
            None => Asked::Nothing,
        }
    }

    fn record(&mut self, rules: &Rules, report: Report) -> Option<WholeEnergy> {
        self.remember(report);
        match report {
            Report::Taken { pickup, .. } => self.inventory.take(pickup, &rules.switches_off),
            Report::Happened(_)
            | Report::ZebetiteDestroyed
            | Report::Defeated { .. }
            | Report::DoorOpened(_)
            | Report::MapStation(_)
            | Report::MapOnArrival(_)
            | Report::LeftArea(_)
            | Report::Saved { .. }
            | Report::ItemsPlaced(_) => None,
        }
    }

    fn remember(&mut self, report: Report) {
        match report {
            Report::Happened(event) => self.events.insert(event),
            Report::ZebetiteDestroyed => self.zebetites = self.zebetites.destroyed_one(),
            Report::Defeated { boss, area } => self.defeated[area].insert(boss),
            Report::Taken { location, .. } => self.emptied = self.emptied.remembered(location),
            Report::DoorOpened(door) => self.opened = self.opened.remembered(door),
            Report::MapStation(area) => {
                self.maps = changed_in(self.maps, area, MapChange::Downloaded);
            }
            Report::MapOnArrival(entered) => {
                self.maps = changed_in(self.maps, entered, MapChange::Entered);
            }
            Report::LeftArea(left) => self.maps = changed_in(self.maps, left, MapChange::Left),
            Report::Saved { area, station } => {
                let _ = self.stations[area].insert(station);
            }
            Report::ItemsPlaced(count) => self.items_placed += count,
        }
    }
}

#[derive(Clone, Copy)]
enum MapChange {
    Downloaded,
    Entered,
    Left,
}

impl MapChange {
    const fn apply(self, status: MapStatus) -> MapStatus {
        match self {
            Self::Downloaded => MapStatus::Downloaded,
            Self::Entered => status.entered(),
            Self::Left => status.left(),
        }
    }
}

fn changed_in(
    maps: EnumMap<Area, MapStatus>,
    area: Area,
    change: MapChange,
) -> EnumMap<Area, MapStatus> {
    maps.map(|at, was| if at == area { change.apply(was) } else { was })
}
