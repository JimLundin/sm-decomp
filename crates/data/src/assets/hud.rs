use super::start::{Look, Picture};
use rooms::doors::ColourGroup;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ItemIcons {
    pub missiles: [[Look; 3]; 2],
    pub other: [[[Look; 2]; 2]; 4],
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PassageColourGroups {
    #[serde(with = "serde_big_array::BigArray")]
    pub groups: [ColourGroup; 256],
}

#[must_use]
pub fn passage_colour_groups() -> PassageColourGroups {
    PassageColourGroups {
        groups: std::array::from_fn(passage_colour_group),
    }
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
