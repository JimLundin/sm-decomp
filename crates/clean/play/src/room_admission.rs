use crate::room_work::WeaponWork;
use player::State;
use projectiles::CannonClock;
use rooms::doors::{Activity, Report};
use sound::EffectOffer;
use types::{Facing, weapons::UpdateMode};

use crate::population::ContactGeometry;

pub use types::{PadHold, RoomLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomPlayerAdmission {
    pub lock: RoomLock,
    pub pad: PadHold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponRefusal {
    LockedPad,
    LivePassage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponOffer {
    pub mode: UpdateMode,
    pub clock: CannonClock,
}

impl RoomPlayerAdmission {
    pub const fn weapon_opportunity(
        self,
        work: WeaponWork,
        facing: Facing,
        clock: CannonClock,
    ) -> Result<Option<WeaponOffer>, WeaponRefusal> {
        if matches!(work, WeaponWork::LivePassage) {
            return Err(WeaponRefusal::LivePassage);
        }
        let begun = matches!(work, WeaponWork::Play(start) if start.has_begun());
        if !begun {
            return Ok(None);
        }
        if matches!(self.pad, PadHold::Holding) {
            return match self.lock {
                RoomLock::Locked => Err(WeaponRefusal::LockedPad),
                RoomLock::Open => Ok(None),
            };
        }
        let mode = match (self.lock, facing) {
            (RoomLock::Locked, _) | (_, Facing::Screen) => UpdateMode::ShotsOnly,
            _ => UpdateMode::WithCannon,
        };
        Ok(Some(WeaponOffer { mode, clock }))
    }

    pub(crate) const fn is_player_held(self) -> bool {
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

    pub(crate) const fn contact_geometry(self) -> ContactGeometry {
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
