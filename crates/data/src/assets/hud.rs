use super::start::{Look, Picture};
use rooms::doors::ColourGroup;

pub type Icon<const ACROSS: usize> = [[Look; ACROSS]; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemIcons {
    pub missiles: Icon<3>,
    pub other: [Icon<2>; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

#[must_use]
pub fn passage_colour_groups() -> [ColourGroup; render::PALETTE_SLOTS] {
    std::array::from_fn(passage_colour_group)
}

const fn passage_colour_group(index: usize) -> ColourGroup {
    match index {
        9 | 10 | 13 | 14 | 17..=19 | 29 => ColourGroup::Lit,
        20..=23 | 28 => ColourGroup::Icon,
        209 | 210 | 212 | 221 => ColourGroup::Timer,
        196 => ColourGroup::Visor,
        _ => ColourGroup::Other,
    }
}
