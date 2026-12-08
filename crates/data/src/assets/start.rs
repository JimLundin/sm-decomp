use crate::assets::art::{Cell, RowColours};
use crate::room::{Area, DoorKey, RoomKey};
pub use types::{Flip, Look, Picture};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewGame {
    pub her_row: RowColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StartKey {
    pub area: Area,
    pub number: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartPlace {
    pub key: StartKey,
    pub room: RoomKey,
    pub doorway: Option<DoorKey>,
    pub view: (u16, u16),
    pub her: (u16, u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NamedStart {
    LandingSite,
    StationStart,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Starts {
    pub places: Vec<StartPlace>,
    pub named: Vec<(NamedStart, StartKey)>,
}

impl Starts {
    #[must_use]
    pub fn place(&self, key: StartKey) -> Option<&StartPlace> {
        self.places.iter().find(|place| place.key == key)
    }

    #[must_use]
    pub fn named(&self, name: NamedStart) -> Option<&StartPlace> {
        self.named
            .iter()
            .find_map(|&(known, key)| (known == name).then_some(key))
            .and_then(|key| self.place(key))
    }

    #[must_use]
    pub fn station_start(&self) -> Option<&StartPlace> {
        self.named(NamedStart::StationStart)
    }

    pub fn entering(&self, room: RoomKey) -> impl Iterator<Item = &StartPlace> {
        self.places.iter().filter(move |place| place.room == room)
    }
}

pub type MapPreview = [[Option<Look>; 5]; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hud {
    pub frame: [[Cell; 32]; 4],
    pub preview: MapPreview,
}

#[cfg(test)]
mod tests;
