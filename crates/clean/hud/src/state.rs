use enum_map::EnumMap;
use types::supplies::{Ammo, MissileSelection, Selectable};

use crate::countdown::Countdown;
use crate::map::MapCellSet;
use crate::tile::HudGrid;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Shown {
    pub energy: u16,
    pub ammo: EnumMap<Ammo, u16>,
    pub highlighted: Option<Selectable>,
}

impl Shown {
    pub(crate) const fn highlight(&mut self, selected: Option<Selectable>) {
        self.highlighted = selected;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Selection {
    None,
    Item(Selectable),
    OneShot(Selectable),
}

impl Selection {
    #[must_use]
    pub const fn of_item(item: Option<Selectable>) -> Self {
        match item {
            Some(selected) => Self::Item(selected),
            None => Self::None,
        }
    }

    #[must_use]
    pub const fn item(self) -> Option<Selectable> {
        match self {
            Self::None => None,
            Self::Item(item) | Self::OneShot(item) => Some(item),
        }
    }

    #[must_use]
    pub const fn missile_selection(self) -> MissileSelection {
        match self {
            Self::Item(Selectable::Ammo(Ammo::Missiles)) => MissileSelection::Selected,
            Self::OneShot(Selectable::Ammo(Ammo::Missiles)) => MissileSelection::OneShot,
            Self::None | Self::Item(_) | Self::OneShot(_) => MissileSelection::Unselected,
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

#[cfg(test)]
mod tests;
