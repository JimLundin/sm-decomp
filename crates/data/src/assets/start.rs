use super::InvalidContent;
use crate::assets::art::{Cell, RowColours};
use crate::room::Area;
use rooms::loader::RoomId;
use types::keyed::{Row, Table};
use types::{DoorwayId, NamedStart, Pair};
pub use types::{Flip, Look, Picture};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NewGame {
    pub samus_row: RowColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct StartKey {
    pub area: Area,
    pub number: u16,
}

impl Ord for StartKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.area
            .cmp(&other.area)
            .then_with(|| self.number.cmp(&other.number))
    }
}

impl PartialOrd for StartKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StartPlace {
    pub room: Option<RoomId>,
    pub doorway: Option<DoorwayId>,
    pub view: Pair<u16>,
    pub samus: Pair<u16>,
}

pub type PlaceRow = Row<StartKey, StartPlace>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Names {
    pub station: StartKey,
    pub landing: StartKey,
    pub elsewhere: Option<StartKey>,
}

impl Names {
    #[must_use]
    pub const fn key(self, name: NamedStart) -> Option<StartKey> {
        match name {
            NamedStart::StationStart => Some(self.station),
            NamedStart::LandingSite => Some(self.landing),
            NamedStart::Elsewhere => self.elsewhere,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "StartRows")]
pub struct Starts {
    places: Table<StartKey, StartPlace>,
    names: Names,
}

#[derive(serde::Deserialize)]
struct StartRows {
    places: Table<StartKey, StartPlace>,
    names: Names,
}

impl TryFrom<StartRows> for Starts {
    type Error = super::ContentRowError;

    fn try_from(rows: StartRows) -> Result<Self, Self::Error> {
        Self::new(rows.places, rows.names).map_err(|_| super::ContentRowError::InvalidStart)
    }
}

const NAMES: [NamedStart; 3] = [
    NamedStart::StationStart,
    NamedStart::LandingSite,
    NamedStart::Elsewhere,
];

fn validate_name(
    places: &Table<StartKey, StartPlace>,
    names: Names,
    name: NamedStart,
) -> Result<(), InvalidContent> {
    if let Some(key) = names.key(name) {
        let _ = places.get(key).ok_or(InvalidContent::NamedStart(name))?;
    }
    Ok(())
}

impl Starts {
    pub fn new(places: Table<StartKey, StartPlace>, names: Names) -> Result<Self, InvalidContent> {
        for name in NAMES {
            validate_name(&places, names, name)?;
        }
        Ok(Self { places, names })
    }

    #[must_use]
    pub const fn names(&self) -> Names {
        self.names
    }

    #[must_use]
    pub const fn places(&self) -> &Table<StartKey, StartPlace> {
        &self.places
    }

    #[must_use]
    pub fn named(&self, name: NamedStart) -> Option<&StartPlace> {
        self.places.get(self.names.key(name)?)
    }

    pub fn names_at(&self, key: StartKey) -> impl Iterator<Item = NamedStart> {
        NAMES
            .into_iter()
            .filter(move |&name| self.names.key(name) == Some(key))
    }

    #[must_use]
    pub fn station_start(&self) -> Option<&StartPlace> {
        self.named(NamedStart::StationStart)
    }

    pub fn entering(&self, room: RoomId) -> impl Iterator<Item = &PlaceRow> {
        self.places
            .iter()
            .filter(move |place| place.value.room == Some(room))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Hud {
    pub frame: [[Cell; 32]; 4],
    pub preview: [[Option<Look>; 5]; 3],
}

#[cfg(test)]
mod tests;
