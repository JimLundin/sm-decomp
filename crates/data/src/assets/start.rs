use super::InvalidContent;
use crate::assets::art::{Cell, RowColours};
use crate::room::Area;
use rooms::loader::RoomId;
use types::{DoorwayId, NamedStart, Pair};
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
    pub view: Pair<u16>,
    pub her: Pair<u16>,
}

impl StartPlace {
    pub(super) fn validate_links(&self) -> Result<(), InvalidContent> {
        let invalid = InvalidContent::Start(self.key);
        if let Some(room) = self.room {
            let _ = super::world::rooms::ROOMS.name(room).ok_or(invalid)?;
        }
        if let Some(door) = self.doorway {
            let _ = super::world::doorways::DOORWAYS.name(door).ok_or(invalid)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NamedStartRow {
    pub name: NamedStart,
    pub key: StartKey,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "StartRows")]
pub struct Starts {
    places: Vec<StartPlace>,
    named: Vec<NamedStartRow>,
}

#[derive(serde::Deserialize)]
struct StartRows {
    places: Vec<StartPlace>,
    named: Vec<NamedStartRow>,
}

impl TryFrom<StartRows> for Starts {
    type Error = super::RowFault;

    fn try_from(rows: StartRows) -> Result<Self, Self::Error> {
        Self::new(rows.places, rows.named).map_err(|_| super::RowFault::InvalidStart)
    }
}

fn check_named(
    places: &[StartPlace],
    named: &[NamedStartRow],
    seen: usize,
    row: &NamedStartRow,
) -> Result<(), InvalidContent> {
    let first = named.iter().position(|other| other.name == row.name);
    match (places.iter().find(|place| place.key == row.key), first) {
        (Some(_), Some(at)) if at == seen => Ok(()),
        _ => Err(InvalidContent::NamedStart(row.name)),
    }
}

const fn place_key(place: &StartPlace) -> StartKey {
    place.key
}

impl Starts {
    pub fn new(places: Vec<StartPlace>, named: Vec<NamedStartRow>) -> Result<Self, InvalidContent> {
        let _ = super::positions(&places, place_key).map_err(InvalidContent::Start)?;
        for (seen, row) in named.iter().enumerate() {
            check_named(&places, &named, seen, row)?;
        }
        Ok(Self { places, named })
    }

    pub(crate) fn validate(&self) -> Result<(), InvalidContent> {
        for name in [NamedStart::StationStart, NamedStart::LandingSite] {
            let _ = self.named(name).ok_or(InvalidContent::NamedStart(name))?;
        }
        Ok(())
    }

    #[must_use]
    pub fn places(&self) -> &[StartPlace] {
        &self.places
    }

    #[must_use]
    pub fn place(&self, key: StartKey) -> Option<&StartPlace> {
        self.places.iter().find(|place| place.key == key)
    }

    #[must_use]
    pub fn named(&self, name: NamedStart) -> Option<&StartPlace> {
        let row = self.named.iter().find(|row| row.name == name)?;
        self.place(row.key)
    }

    #[must_use]
    pub fn names_at(&self, key: StartKey) -> Vec<NamedStart> {
        self.named
            .iter()
            .filter(|row| row.key == key)
            .map(|row| row.name)
            .collect()
    }

    #[must_use]
    pub fn station_start(&self) -> Option<&StartPlace> {
        self.named(NamedStart::StationStart)
    }

    #[must_use]
    pub fn entering(&self, room: RoomId) -> Vec<&StartPlace> {
        self.places
            .iter()
            .filter(move |place| place.room == Some(room))
            .collect()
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
