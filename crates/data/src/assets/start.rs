use crate::assets::art::{Cell, RowColours};
use crate::room::RoomKey;
pub use types::{Flip, Look, Picture};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewGame {
    pub room: RoomKey,
    pub view: (u16, u16),
    pub her: (u16, u16),
    pub station: u16,
    pub her_row: RowColours,
}

pub type MapPreview = [[Option<Look>; 5]; 3];

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hud {
    pub frame: [[Cell; 32]; 4],
    pub preview: MapPreview,
}
