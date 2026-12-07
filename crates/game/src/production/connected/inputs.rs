use serde::{Deserialize, Serialize};
use types::{Buttons, Item, Parity, Set};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraInputs {
    pub screens: Vec<Screen>,
    pub size: [u16; 2],
    pub heights: [u16; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraFrame {
    pub time_stopped: bool,
    pub lead_set: Option<Lead>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Screen {
    Open,
    Closed,
    Short,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lead {
    Ahead,
    Left,
    Right,
    Near,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Inactive,
    Unqualified,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inputs {
    pub held: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    pub parity: Parity,
    pub energy: types::WholeEnergy,
    pub liquid: player::appearance::Liquid,
    pub sounds_waiting: player::appearance::SoundsWaiting,
    pub activities: Set<player::appearance::Activity>,
    pub charge: player::appearance::Charge,
    pub suit: player::appearance::Suit,
    pub grapple: player::appearance::GrappleActivity,
    pub geometry: crate::production::world::MovementWorld,
    pub camera: CameraInputs,
    pub camera_frame: CameraFrame,
    pub activity: Activity,
}
