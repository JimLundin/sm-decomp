use types::Look;

use crate::grid::{Place, at, plus};
use crate::item::{Ammo, SelectableItem};

pub const TANKS: [Place; 14] = [
    at(1, 1),
    at(2, 1),
    at(3, 1),
    at(4, 1),
    at(5, 1),
    at(6, 1),
    at(7, 1),
    at(1, 0),
    at(2, 0),
    at(3, 0),
    at(4, 0),
    at(5, 0),
    at(6, 0),
    at(7, 0),
];

pub const ENERGY_DIGITS: [Place; 2] = [at(6, 2), at(7, 2)];

const MISSILES_DIGITS: [Place; 3] = [at(10, 2), at(11, 2), at(12, 2)];
const SUPER_MISSILES_DIGITS: [Place; 2] = [at(14, 2), at(15, 2)];
const POWER_BOMBS_DIGITS: [Place; 2] = [at(17, 2), at(18, 2)];

pub const fn ammo_digits(ammo: Ammo) -> &'static [Place] {
    match ammo {
        Ammo::Missiles => &MISSILES_DIGITS,
        Ammo::SuperMissiles => &SUPER_MISSILES_DIGITS,
        Ammo::PowerBombs => &POWER_BOMBS_DIGITS,
    }
}

pub const RESERVE_SIGN: Place = at(8, 0);

pub const fn icon_top_left(item: SelectableItem) -> Place {
    match item {
        SelectableItem::Ammo(Ammo::Missiles) => at(10, 0),
        SelectableItem::Ammo(Ammo::SuperMissiles) => at(14, 0),
        SelectableItem::Ammo(Ammo::PowerBombs) => at(17, 0),
        SelectableItem::GrappleBeam => at(20, 0),
        SelectableItem::XRayScope => at(23, 0),
    }
}

pub const HER_CELL: Place = at(28, 1);

pub const WINDOW_REACH: Place = at(2, 1);

pub fn laid<'p>(
    top_left: Place,
    rows: impl IntoIterator<Item = &'p [Look]>,
) -> impl Iterator<Item = (Place, Look)> {
    (0..).zip(rows).flat_map(move |(down, row)| {
        (0..)
            .zip(row)
            .map(move |(across, &look)| (plus(top_left, at(across, down)), look))
    })
}
