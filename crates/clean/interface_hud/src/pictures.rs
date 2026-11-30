use serde::{Deserialize, Serialize};
use types::{Look, Picture};

use crate::item::{Ammo, SelectableItem};
use crate::tile::{BLANK_COLOURS, Tile};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Icons {
    pub missiles: [[Look; 3]; 2],
    pub super_missiles: [[Look; 2]; 2],
    pub power_bombs: [[Look; 2]; 2],
    pub grapple_beam: [[Look; 2]; 2],
    pub x_ray_scope: [[Look; 2]; 2],
}

impl Icons {
    #[must_use]
    pub fn of(&self, item: SelectableItem) -> [&[Look]; 2] {
        match item {
            SelectableItem::Ammo(Ammo::Missiles) => rows(&self.missiles),
            SelectableItem::Ammo(Ammo::SuperMissiles) => rows(&self.super_missiles),
            SelectableItem::Ammo(Ammo::PowerBombs) => rows(&self.power_bombs),
            SelectableItem::GrappleBeam => rows(&self.grapple_beam),
            SelectableItem::XRayScope => rows(&self.x_ray_scope),
        }
    }
}

pub fn rows<const ACROSS: usize, const DOWN: usize>(
    looks: &[[Look; ACROSS]; DOWN],
) -> [&[Look]; DOWN] {
    looks.each_ref().map(<[Look; ACROSS]>::as_slice)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct HudPictures {
    pub blank: Picture,
    pub digits: [Look; 10],
    pub full_tank: Look,
    pub empty_tank: Look,
    pub reserve_sign: [[Look; 2]; 3],
    pub icons: Icons,
    pub map_blank: Look,
    pub diagonal: Picture,
}

impl HudPictures {
    #[must_use]
    pub const fn blank_cell(&self) -> Tile {
        Tile::new(Look::unflipped(self.blank), BLANK_COLOURS)
    }
}
