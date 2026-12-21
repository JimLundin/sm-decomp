use crate::assets::art::{Cell, RowColours};
use crate::room::Area;
use rooms::loader::RoomId;
use types::{DoorwayId, NamedStart};
pub use types::{Flip, Look, Picture};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NewGame {
    pub her_row: RowColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct StartKey {
    pub area: Area,
    pub number: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StartPlace {
    pub key: StartKey,
    pub room: Option<RoomId>,
    pub doorway: Option<DoorwayId>,
    pub view: (u16, u16),
    pub her: (u16, u16),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Starts {
    pub places: Vec<StartPlace>,
    pub named: Vec<(NamedStart, StartKey)>,
}

impl Starts {
    pub(crate) fn validate(&self) -> Result<(), super::InvalidContent> {
        use super::InvalidContent;

        let mut keys = std::collections::HashSet::new();
        if let Some(place) = self.places.iter().find(|place| !keys.insert(place.key)) {
            return Err(InvalidContent::Start(place.key));
        }
        if let Some((_, &(name, _))) = self.named.iter().enumerate().find(|(index, (name, key))| {
            self.named
                .iter()
                .take(*index)
                .any(|(earlier, _)| earlier == name)
                || !keys.contains(key)
        }) {
            return Err(InvalidContent::NamedStart(name));
        }
        if let Some(name) = [NamedStart::StationStart, NamedStart::LandingSite]
            .into_iter()
            .find(|&name| self.named(name).is_none())
        {
            return Err(InvalidContent::NamedStart(name));
        }
        Ok(())
    }

    #[must_use]
    pub fn place(&self, key: StartKey) -> Option<&StartPlace> {
        self.places.iter().find(|place| place.key == key)
    }

    #[must_use]
    pub fn named(&self, name: NamedStart) -> Option<&StartPlace> {
        self.named
            .iter()
            .find(|&&(known, _)| known == name)
            .and_then(|&(_, key)| self.place(key))
    }

    #[must_use]
    pub fn station_start(&self) -> Option<&StartPlace> {
        self.named(NamedStart::StationStart)
    }

    pub fn entering(&self, room: RoomId) -> impl Iterator<Item = &StartPlace> {
        self.places
            .iter()
            .filter(move |place| place.room == Some(room))
    }
}

pub type MapPreview = [[Option<Look>; 5]; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hud {
    pub frame: [[Cell; 32]; 4],
    pub preview: MapPreview,
}

#[cfg(test)]
mod tests;
