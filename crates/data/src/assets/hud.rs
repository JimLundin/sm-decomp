use super::start::{Look, Picture};

pub type Icon<const ACROSS: usize> = [[Look; ACROSS]; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemIcons {
    pub missiles: Icon<3>,
    pub super_missiles: Icon<2>,
    pub power_bombs: Icon<2>,
    pub grapple_beam: Icon<2>,
    pub x_ray_scope: Icon<2>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudPictures {
    pub blank: Picture,
    pub digits: [Look; 10],
    pub full_tank: Look,
    pub empty_tank: Look,
    pub reserve_sign: [[Look; 2]; 3],
    pub icons: ItemIcons,
    pub map_blank: Look,
    pub diagonal: Picture,
}
