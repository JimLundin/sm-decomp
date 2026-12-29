use serde::{Deserialize, Serialize};
use types::{Look, Picture};

use crate::tile::{BLANK_COLOURS, Tile};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Icons {
    pub missiles: [[Look; 3]; 2],
    pub super_missiles: [[Look; 2]; 2],
    pub power_bombs: [[Look; 2]; 2],
    pub grapple_beam: [[Look; 2]; 2],
    pub x_ray_scope: [[Look; 2]; 2],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct HudPictures {
    pub blank: Picture,
    pub digits: [Look; crate::figures::Digit::COUNT],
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
