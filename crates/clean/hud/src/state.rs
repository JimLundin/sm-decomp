use enum_map::EnumMap;

use crate::countdown::Countdown;
use crate::item::{Ammo, SelectableItem};
use crate::map::MapCellSet;
use crate::tile::HudGrid;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Shown {
    pub energy: u16,
    pub ammo: EnumMap<Ammo, u16>,
    pub highlighted: Option<SelectableItem>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Selection {
    None,
    Item(SelectableItem),
    OneShot(SelectableItem),
}

impl Selection {
    #[must_use]
    pub const fn item(self) -> Option<SelectableItem> {
        match self {
            Self::None => None,
            Self::Item(item) | Self::OneShot(item) => Some(item),
        }
    }

    #[must_use]
    pub const fn one_shot(self) -> Option<SelectableItem> {
        match self {
            Self::None | Self::Item(_) => None,
            Self::OneShot(item) => Some(item),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum MiniMapPower {
    On,
    Off,
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct HudState {
    pub grid: HudGrid,
    pub shown: Shown,
    pub selection: Selection,
    pub explored: MapCellSet,
    pub mini_map: MiniMapPower,
    pub countdown: Countdown,
}
