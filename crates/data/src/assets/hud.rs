use super::start::{Look, Picture};

pub type Icon<const ACROSS: usize> = [[Look; ACROSS]; 2];

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemIcons {
    pub missiles: Icon<3>,
    pub other: [Icon<2>; 4],
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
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
