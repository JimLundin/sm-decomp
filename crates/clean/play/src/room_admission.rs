use rooms::doors::{Activity, Report};
use types::Position;

use crate::population::ContactGeometry;
use crate::running_population::{RunningCut, ScheduledTurn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomLock {
    Open,
    Locked,
}

impl From<bool> for RoomLock {
    fn from(locked: bool) -> Self {
        if locked { Self::Locked } else { Self::Open }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadHold {
    Released,
    Holding,
}

impl From<bool> for PadHold {
    fn from(holding: bool) -> Self {
        if holding {
            Self::Holding
        } else {
            Self::Released
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomPlayerAdmission {
    pub lock: RoomLock,
    pub pad: PadHold,
}

impl RoomPlayerAdmission {
    pub fn running_cut<A, P>(
        self,
        population: ScheduledTurn<A>,
        ordinary: impl FnOnce() -> P,
        start: Position,
    ) -> RunningCut<A, P> {
        RunningCut {
            population,
            player: self.player(ordinary),
            start,
            contact_geometry: self.contact_geometry(),
        }
    }

    fn player<P>(self, ordinary: impl FnOnce() -> P) -> ScheduledTurn<P> {
        match (self.lock, self.pad) {
            (RoomLock::Open, PadHold::Released) => ScheduledTurn::Admitted(ordinary()),
            (RoomLock::Locked, _) | (_, PadHold::Holding) => ScheduledTurn::Held,
        }
    }

    const fn contact_geometry(self) -> ContactGeometry {
        match self.lock {
            RoomLock::Open => ContactGeometry::Available,
            RoomLock::Locked => ContactGeometry::Withheld,
        }
    }
}

pub fn passage_pad<T>(report: &Report, carried: T, visit: impl FnOnce(T) -> T) -> T {
    if report.runs[Activity::Projectiles] {
        visit(carried)
    } else {
        carried
    }
}
