use super::Release;
use crate::domain::ContactRefusal;
use types::{Beam, Set};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerPose {
    Standing,
    Running,
    StraightJump,
    Crouch,
    Fall,
    Moonwalk,
    WallStop,
    GroundTurn,
    JumpTurn,
    FallTurn,
    SpinJump,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquipmentActivity {
    Inactive,
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerAdmission {
    pub selection: hud::Selection,
    pub pose: PowerPose,
    pub active_beams: Set<Beam>,
    pub charge: u16,
    pub hyper: EquipmentActivity,
    pub grapple: EquipmentActivity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PowerRefusal<R> {
    UnsupportedVisit,
    UnsupportedPower,
    World(ContactRefusal<R>),
}

impl PowerAdmission {
    pub(super) fn release<R>(
        self,
        pending: Option<super::FiringDirection>,
    ) -> Result<Release<'static>, PowerRefusal<R>> {
        if self.selection != hud::Selection::None
            || !self.active_beams.is_empty()
            || self.charge != 0
            || self.hyper == EquipmentActivity::Active
            || self.grapple == EquipmentActivity::Active
        {
            return Err(PowerRefusal::UnsupportedPower);
        }
        let forward_shoot = match self.pose {
            PowerPose::Standing
            | PowerPose::Running
            | PowerPose::StraightJump
            | PowerPose::Crouch
            | PowerPose::Fall
            | PowerPose::Moonwalk
            | PowerPose::WallStop => true,
            PowerPose::GroundTurn | PowerPose::JumpTurn | PowerPose::FallTurn => pending.is_some(),
            PowerPose::SpinJump => false,
            PowerPose::Unsupported => return Err(PowerRefusal::UnsupportedPower),
        };
        Ok(if forward_shoot {
            Release::Beam
        } else {
            Release::Suppressed
        })
    }
}
