use types::supplies::{Ammo, Selectable};

pub(crate) const fn next_item(current: Option<Selectable>) -> Option<Selectable> {
    match current {
        None => Some(Selectable::Ammo(Ammo::Missiles)),
        Some(Selectable::Ammo(Ammo::Missiles)) => Some(Selectable::Ammo(Ammo::SuperMissiles)),
        Some(Selectable::Ammo(Ammo::SuperMissiles)) => Some(Selectable::Ammo(Ammo::PowerBombs)),
        Some(Selectable::Ammo(Ammo::PowerBombs)) => Some(Selectable::GrappleBeam),
        Some(Selectable::GrappleBeam) => Some(Selectable::XRayScope),
        Some(Selectable::XRayScope) => None,
    }
}
