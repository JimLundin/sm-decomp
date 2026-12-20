use player::State;
use rooms::doors::{Activity, Report};
use sound::EffectOffer;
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
        if self.holds_player() {
            ScheduledTurn::Held
        } else {
            ScheduledTurn::Admitted(ordinary())
        }
    }

    const fn holds_player(self) -> bool {
        matches!(self.lock, RoomLock::Locked) || matches!(self.pad, PadHold::Holding)
    }

    /// Keeps the starting action on the admitted preparation of locked work.
    pub const fn prepare_held(self, player: &mut State) {
        if matches!(self.lock, RoomLock::Locked) {
            player.appearance.prepare_action(player.figure.pose.action);
        }
    }

    /// Supplies the held player's sound when ordinary Play reaches normal drawing.
    #[must_use]
    pub const fn held_drawing(self, player: &State) -> Option<EffectOffer> {
        if self.holds_player() {
            player.drawing_sound()
        } else {
            None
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
