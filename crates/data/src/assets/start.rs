use std::collections::HashMap;

use super::InvalidContent;
use crate::assets::art::{Cell, RowColours};
use crate::room::Area;
use enum_map::EnumMap;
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
            let _ = super::world::rooms::name(room).ok_or(invalid)?;
        }
        if let Some(door) = self.doorway {
            let _ = super::world::doorways::name(door).ok_or(invalid)?;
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
    #[serde(skip)]
    by_place: HashMap<StartKey, usize>,
    #[serde(skip)]
    by_name: EnumMap<NamedStart, Option<usize>>,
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

fn named_places(
    named: &[NamedStartRow],
    by_place: &HashMap<StartKey, usize>,
) -> Result<EnumMap<NamedStart, Option<usize>>, InvalidContent> {
    let mut by_name = EnumMap::default();
    for row in named {
        name_place(&mut by_name, row, by_place)?;
    }
    Ok(by_name)
}

fn name_place(
    by_name: &mut EnumMap<NamedStart, Option<usize>>,
    &NamedStartRow { name, key }: &NamedStartRow,
    by_place: &HashMap<StartKey, usize>,
) -> Result<(), InvalidContent> {
    let index = by_place
        .get(&key)
        .copied()
        .ok_or(InvalidContent::NamedStart(name))?;
    match by_name[name].replace(index) {
        Some(_) => Err(InvalidContent::NamedStart(name)),
        None => Ok(()),
    }
}

const fn place_key(place: &StartPlace) -> StartKey {
    place.key
}

impl Starts {
    pub fn new(places: Vec<StartPlace>, named: Vec<NamedStartRow>) -> Result<Self, InvalidContent> {
        let by_place = super::positions(&places, place_key).map_err(InvalidContent::Start)?;
        let by_name = named_places(&named, &by_place)?;
        Ok(Self {
            places,
            named,
            by_place,
            by_name,
        })
    }

    pub(crate) fn validate(&self) -> Result<(), InvalidContent> {
        for name in [NamedStart::StationStart, NamedStart::LandingSite] {
            let _ = self.by_name[name].ok_or(InvalidContent::NamedStart(name))?;
        }
        Ok(())
    }

    #[must_use]
    pub fn places(&self) -> &[StartPlace] {
        &self.places
    }

    #[must_use]
    pub fn place(&self, key: StartKey) -> Option<&StartPlace> {
        self.places.get(self.by_place.get(&key).copied()?)
    }

    #[must_use]
    pub fn named(&self, name: NamedStart) -> Option<&StartPlace> {
        self.places.get(self.by_name[name]?)
    }

    #[must_use]
    pub fn names_at(&self, key: StartKey) -> Vec<NamedStart> {
        let at = self.by_place.get(&key);
        self.by_name
            .iter()
            .filter(move |(_, place)| at.is_some() && place.as_ref() == at)
            .map(|(name, _)| name)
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
