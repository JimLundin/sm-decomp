use core::num::Wrapping;

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};

use types::options::Settings;
use types::save_files::ControlBindings;
use types::supplies::{Ammo, Selectable, Stock};
use types::{Facing, Pair, Position, Radius, ZERO};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supplies {
    pub energy_capacity: u16,
    pub ammunition: EnumMap<Ammo, Stock>,
    pub reserves: Stock,
}

impl Supplies {
    pub fn restock(&mut self, ammo: Ammo, stock: Stock) {
        self.ammunition[ammo] = stock;
    }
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
    pub missiles: Stock,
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

impl IntroEntryState {
    pub fn rebind(
        &mut self,
        control: types::save_files::Control,
        binding: types::save_files::Binding,
    ) {
        self.controls[control] = binding;
    }

    pub fn hold_missiles(&mut self, count: u16) {
        self.supplies = Supplies {
            ammunition: self
                .supplies
                .ammunition
                .map(|ammo, stock| with_missiles(ammo, stock, count)),
            ..self.supplies
        };
    }
}

fn with_missiles(ammo: Ammo, stock: Stock, count: u16) -> Stock {
    if ammo == Ammo::Missiles {
        Stock { count, ..stock }
    } else {
        stock
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Creation {
    pub energy: u16,
}

impl Creation {
    pub const CENTRE: Position = Pair { x: ZERO, y: ZERO };

    pub const FACING: Facing = Facing::Screen;

    pub const SELECTION: Option<Selectable> = None;

    pub const RADIUS: Radius = Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
}
