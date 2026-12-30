use types::Look;
use types::supplies::{Ammo, Selectable};

use crate::grid::{Place, at};
use crate::pictures::Icons;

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

const DECIMAL: u16 = 10;

enum DecimalColumn {
    Units,
    Tens,
    Hundreds,
}

impl DecimalColumn {
    fn digit(&self, number: u16) -> usize {
        let through_column = match self {
            Self::Units => number,
            Self::Tens => number / DECIMAL,
            Self::Hundreds => number / DECIMAL / DECIMAL,
        };
        usize::from(through_column % DECIMAL)
    }
}

pub(crate) struct NumberCell {
    place: Place,
    column: DecimalColumn,
}

impl NumberCell {
    pub(crate) fn picture(&self, number: u16, digits: &[Look]) -> Option<PictureCell> {
        Some(PictureCell {
            place: self.place,
            look: digits.get(self.column.digit(number)).copied()?,
        })
    }
}

pub(crate) const ENERGY_DIGITS: [NumberCell; 2] = [
    NumberCell {
        column: DecimalColumn::Units,
        place: Place { x: 7, y: 2 },
    },
    NumberCell {
        column: DecimalColumn::Tens,
        place: Place { x: 6, y: 2 },
    },
];

const MISSILES_DIGITS: [NumberCell; 3] = [
    NumberCell {
        column: DecimalColumn::Units,
        place: Place { x: 12, y: 2 },
    },
    NumberCell {
        column: DecimalColumn::Tens,
        place: Place { x: 11, y: 2 },
    },
    NumberCell {
        column: DecimalColumn::Hundreds,
        place: Place { x: 10, y: 2 },
    },
];
const SUPER_MISSILES_DIGITS: [NumberCell; 2] = [
    NumberCell {
        column: DecimalColumn::Units,
        place: Place { x: 15, y: 2 },
    },
    NumberCell {
        column: DecimalColumn::Tens,
        place: Place { x: 14, y: 2 },
    },
];
const POWER_BOMBS_DIGITS: [NumberCell; 2] = [
    NumberCell {
        column: DecimalColumn::Units,
        place: Place { x: 18, y: 2 },
    },
    NumberCell {
        column: DecimalColumn::Tens,
        place: Place { x: 17, y: 2 },
    },
];

pub(crate) const fn ammo_digits(ammo: Ammo) -> &'static [NumberCell] {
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

pub(crate) const SAMUS_CELL: Place = at(28, 1);

pub(crate) struct PictureCell {
    pub place: Place,
    pub look: Look,
}

pub(crate) fn laid_icon(top_left: Place, icons: &Icons, item: Selectable) -> Vec<PictureCell> {
    match item {
        Selectable::Ammo(Ammo::Missiles) => laid(top_left, &icons.missiles).collect(),
        Selectable::Ammo(Ammo::SuperMissiles) => laid(top_left, &icons.super_missiles).collect(),
        Selectable::Ammo(Ammo::PowerBombs) => laid(top_left, &icons.power_bombs).collect(),
        Selectable::GrappleBeam => laid(top_left, &icons.grapple_beam).collect(),
        Selectable::XRayScope => laid(top_left, &icons.x_ray_scope).collect(),
    }
}

pub(crate) fn laid<const ACROSS: usize, const DOWN: usize>(
    top_left: Place,
    rows: &[[Look; ACROSS]; DOWN],
) -> impl Iterator<Item = PictureCell> {
    rows.iter()
        .scan(top_left.y, move |y, row| {
            Some(row_cells(next_row(top_left.x, y), row))
        })
        .flatten()
}

const fn next_row(x: i32, y: &mut i32) -> Place {
    let next = y.saturating_add(1);
    at(x, core::mem::replace(y, next))
}

fn row_cells(start: Place, row: &[Look]) -> impl Iterator<Item = PictureCell> {
    row.iter()
        .scan(start, |place, &look| Some(next_cell(place, look)))
}

const fn next_cell(place: &mut Place, look: Look) -> PictureCell {
    let next = at(place.x.saturating_add(1), place.y);
    PictureCell {
        place: core::mem::replace(place, next),
        look,
    }
}
