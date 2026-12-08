use types::supplies::{Ammo, Selectable};

pub const CYCLE_ORDER: [Selectable; 5] = [
    Selectable::Ammo(Ammo::Missiles),
    Selectable::Ammo(Ammo::SuperMissiles),
    Selectable::Ammo(Ammo::PowerBombs),
    Selectable::GrappleBeam,
    Selectable::XRayScope,
];
