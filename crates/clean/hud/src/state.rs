use enum_map::EnumMap;
use types::supplies::{Ammo, Selectable};

use crate::countdown::Countdown;
use crate::map::MapCellSet;
use crate::tile::HudGrid;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Shown {
    pub energy: u16,
    pub ammo: EnumMap<Ammo, u16>,
    pub highlighted: Option<Selectable>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Selection {
    None,
    Item(Selectable),
    OneShot(Selectable),
}

impl From<Option<Selectable>> for Selection {
    fn from(item: Option<Selectable>) -> Self {
        match item {
            Some(item) => Self::Item(item),
            None => Self::None,
        }
    }
}

impl Selection {
    #[must_use]
    pub const fn item(self) -> Option<Selectable> {
        match self {
            Self::None => None,
            Self::Item(item) | Self::OneShot(item) => Some(item),
        }
    }

    #[must_use]
    pub const fn one_shot(self) -> Option<Selectable> {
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
