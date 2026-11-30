use serde::{Deserialize, Serialize};

use crate::room_cell::RoomCell;
use crate::save_files::SelectedWeapon;
use crate::{Buttons, Position};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomStart {
    Fight,
    Discovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridSize {
    pub columns: u16,
    pub rows: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollisionGrid {
    pub size: GridSize,
    pub cells: Vec<RoomCell>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroRoomContent {
    pub grid_size: GridSize,
    pub cells: Vec<RoomCell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemoPad {
    pub held: Buttons,
    pub pressed: Buttons,
}

impl DemoPad {
    pub const NEUTRAL: Self = Self {
        held: Buttons(0),
        pressed: Buttons(0),
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroActor {
    pub centre: Position,
    pub previous: Position,
    pub selection: SelectedWeapon,
    pub pad: DemoPad,
}
