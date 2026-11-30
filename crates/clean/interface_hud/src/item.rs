use enum_map::Enum;

#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Enum, serde::Serialize, serde::Deserialize,
)]
pub enum Ammo {
    Missiles,
    SuperMissiles,
    PowerBombs,
}

#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Enum, serde::Serialize, serde::Deserialize,
)]
pub enum SelectableItem {
    Ammo(Ammo),
    GrappleBeam,
    XRayScope,
}

impl SelectableItem {
    pub const ORDER: [Self; 5] = [
        Self::Ammo(Ammo::Missiles),
        Self::Ammo(Ammo::SuperMissiles),
        Self::Ammo(Ammo::PowerBombs),
        Self::GrappleBeam,
        Self::XRayScope,
    ];
}
