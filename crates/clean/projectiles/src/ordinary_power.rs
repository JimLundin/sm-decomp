use crate::domain::ContactRefusal;
use types::supplies::Selectable;
use types::{Beam, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerSelection {
    None,
    Item(Selectable),
    OneShot(Selectable),
}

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
    pub selection: PowerSelection,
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
