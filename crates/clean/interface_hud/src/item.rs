pub use types::supplies::{Ammo, Selectable as SelectableItem};

pub const CYCLE_ORDER: [SelectableItem; 5] = [
    SelectableItem::Ammo(Ammo::Missiles),
    SelectableItem::Ammo(Ammo::SuperMissiles),
    SelectableItem::Ammo(Ammo::PowerBombs),
    SelectableItem::GrappleBeam,
    SelectableItem::XRayScope,
];
