use player::State;
use rooms::doors::{Activity, Report};
use sound::{EffectBatch, EffectOffer};
use types::Position;

use crate::population::{ContactGeometry, PopulationEncounter};
use crate::running_population::{RunningCut, ScheduledTurn};

pub use types::{PadHold, RoomLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomPlayerAdmission {
    pub lock: RoomLock,
    pub pad: PadHold,
}

impl RoomPlayerAdmission {
    pub fn running_cut<
        A,
        R,
        PR,
        P: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<R, PR>,
    >(
        self,
        population: ScheduledTurn<A>,
        ordinary: P,
        start: Position,
    ) -> RunningCut<A, P> {
        RunningCut {
            population,
            player: self.player(ordinary),
            start,
            contact_geometry: self.contact_geometry(),
        }
    }

    fn player<P>(self, ordinary: P) -> ScheduledTurn<P> {
        if self.is_player_held() {
            ScheduledTurn::Held
        } else {
            ScheduledTurn::Admitted(ordinary)
        }
    }

    const fn is_player_held(self) -> bool {
        matches!(self.lock, RoomLock::Locked) || matches!(self.pad, PadHold::Holding)
    }

    pub const fn prepare_held(self, player: &mut State) {
        if matches!(self.lock, RoomLock::Locked) {
            player.appearance.prepare_action(player.figure.pose.action);
        }
    }

    #[must_use]
    pub const fn held_drawing(self, player: &State) -> Option<EffectOffer> {
        if self.is_player_held() {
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
    if report.runs.contains(Activity::Projectiles) {
        visit(carried)
    } else {
        carried
    }
}
