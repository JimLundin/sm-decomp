use core::num::Wrapping;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};

use crate::options::Settings;
use crate::save_files::{Ammunition, ControlBindings, SelectedWeapon, Supply};
use crate::{Facing, Pair, Position, Radius, ZERO};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supplies {
    pub energy_capacity: u16,
    pub ammunition: EnumMap<Ammunition, Supply>,
    pub reserves: Supply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroFile {
    pub energy: u16,
    pub supplies: Supplies,
    pub controls: ControlBindings,
    pub settings: Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlMapChoice {
    Default,
    PlayersOwn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentChange {
    pub missiles: Supply,
    pub map: ControlMapChoice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroInput {
    File(IntroFile),
    Change(EquipmentChange),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Presence {
    Waiting { energy: u16 },
    Created { players_map: ControlBindings },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroEntryState {
    pub supplies: Supplies,
    pub settings: Settings,
    pub controls: ControlBindings,
    pub samus: Presence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Creation {
    pub energy: u16,
}

impl Creation {
    pub const CENTRE: Position = Pair { x: ZERO, y: ZERO };

    pub const FACING: Facing = Facing::Screen;

    pub const SELECTION: SelectedWeapon = SelectedWeapon::Nothing;

    pub const RADIUS: Radius = Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
}
