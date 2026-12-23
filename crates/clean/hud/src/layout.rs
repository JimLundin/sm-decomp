use types::Look;
use types::supplies::{Ammo, Selectable};

use crate::grid::{Place, at};

pub(crate) const TANKS: [Place; 14] = [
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

pub(crate) const ENERGY_DIGITS: [Place; 2] = [at(6, 2), at(7, 2)];

const MISSILES_DIGITS: [Place; 3] = [at(10, 2), at(11, 2), at(12, 2)];
const SUPER_MISSILES_DIGITS: [Place; 2] = [at(14, 2), at(15, 2)];
const POWER_BOMBS_DIGITS: [Place; 2] = [at(17, 2), at(18, 2)];

pub(crate) const fn ammo_digits(ammo: Ammo) -> &'static [Place] {
    match ammo {
        Ammo::Missiles => &MISSILES_DIGITS,
        Ammo::SuperMissiles => &SUPER_MISSILES_DIGITS,
        Ammo::PowerBombs => &POWER_BOMBS_DIGITS,
    }
}

pub(crate) const RESERVE_SIGN: Place = at(8, 0);

pub(crate) const fn icon_top_left(item: Selectable) -> Place {
    match item {
        Selectable::Ammo(Ammo::Missiles) => at(10, 0),
        Selectable::Ammo(Ammo::SuperMissiles) => at(14, 0),
        Selectable::Ammo(Ammo::PowerBombs) => at(17, 0),
        Selectable::GrappleBeam => at(20, 0),
        Selectable::XRayScope => at(23, 0),
    }
}

pub(crate) const HER_CELL: Place = at(28, 1);

pub(crate) struct PictureCell {
    pub place: Place,
    pub look: Look,
}

pub(crate) fn laid<'p>(
    top_left: Place,
    rows: impl IntoIterator<Item = &'p [Look]>,
) -> impl Iterator<Item = PictureCell> {
    let mut y = top_left.y;
    rows.into_iter().flat_map(move |row| {
        let mut place = at(top_left.x, y);
        y = y.saturating_add(1);
        row.iter().map(move |&look| {
            let cell = PictureCell { place, look };
            place.x = place.x.saturating_add(1);
            cell
        })
    })
}
