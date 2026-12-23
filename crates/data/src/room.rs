use serde::{Deserialize, Serialize};
pub use types::{BossKind, Event, Set};

use crate::address::RomAddress;

pub const ROOM_BANK: u8 = 0x8f;
pub const DOOR_BANK: u8 = 0x83;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct RoomKey(pub RomAddress);

impl RoomKey {
    pub const MORPH_BALL_ROOM: Self = Self::from_room_pointer(0x9e9f);

    #[must_use]
    pub const fn from_room_pointer(pointer: u16) -> Self {
        Self(RomAddress::new(ROOM_BANK, pointer))
    }

    #[must_use]
    pub const fn room_pointer(self) -> Option<u16> {
        match self.0.bank {
            ROOM_BANK => Some(self.0.offset),
            _ => None,
        }
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct DoorKey(pub RomAddress);

impl DoorKey {
    #[must_use]
    pub const fn from_door_pointer(pointer: u16) -> Self {
        Self(RomAddress::new(DOOR_BANK, pointer))
    }
}

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub enum Area {
    #[default]
    Crateria,
    Brinstar,
    Norfair,
    WreckedShip,
    Maridia,
    Tourian,
    Ceres,
    Debug,
}

impl From<types::Area> for Area {
    fn from(area: types::Area) -> Self {
        match area {
            types::Area::Crateria => Self::Crateria,
            types::Area::Brinstar => Self::Brinstar,
            types::Area::Norfair => Self::Norfair,
            types::Area::WreckedShip => Self::WreckedShip,
            types::Area::Maridia => Self::Maridia,
            types::Area::Tourian => Self::Tourian,
            types::Area::Ceres => Self::Ceres,
        }
    }
}

impl TryFrom<Area> for types::Area {
    type Error = Area;

    fn try_from(area: Area) -> Result<Self, Area> {
        match area {
            Area::Crateria => Ok(Self::Crateria),
            Area::Brinstar => Ok(Self::Brinstar),
            Area::Norfair => Ok(Self::Norfair),
            Area::WreckedShip => Ok(Self::WreckedShip),
            Area::Maridia => Ok(Self::Maridia),
            Area::Tourian => Ok(Self::Tourian),
            Area::Ceres => Ok(Self::Ceres),
            Area::Debug => Err(area),
        }
    }
}

impl TryFrom<u8> for Area {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, u8> {
        match value {
            0 => Ok(Self::Crateria),
            1 => Ok(Self::Brinstar),
            2 => Ok(Self::Norfair),
            3 => Ok(Self::WreckedShip),
            4 => Ok(Self::Maridia),
            5 => Ok(Self::Tourian),
            6 => Ok(Self::Ceres),
            7 => Ok(Self::Debug),
            other => Err(other),
        }
    }
}

impl From<Area> for u8 {
    fn from(area: Area) -> Self {
        match area {
            Area::Crateria => 0,
            Area::Brinstar => 1,
            Area::Norfair => 2,
            Area::WreckedShip => 3,
            Area::Maridia => 4,
            Area::Tourian => 5,
            Area::Ceres => 6,
            Area::Debug => 7,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MapPosition {
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Screens {
    pub width: u8,
    pub height: u8,
}

impl Screens {
    #[must_use]
    pub fn blocks_across(self) -> u16 {
        u16::from(self.width).wrapping_mul(16)
    }

    #[must_use]
    pub fn blocks(self) -> usize {
        usize::from(self.width)
            .wrapping_mul(usize::from(self.height))
            .wrapping_mul(256)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Scrollers {
    pub up: u8,
    pub down: u8,
}

pub const EVENTS: [(u8, Event); 18] = [
    (0x00, Event::PlanetAwake),
    (0x02, Event::MotherBrainTankBroken),
    (0x06, Event::PhantoonStatueGrey),
    (0x07, Event::RidleyStatueGrey),
    (0x08, Event::DraygonStatueGrey),
    (0x09, Event::KraidStatueGrey),
    (0x0a, Event::TourianOpen),
    (0x0b, Event::GlassTunnelBroken),
    (0x0c, Event::AcidReceded),
    (0x0d, Event::ShaktoolPath),
    (0x0e, Event::TimeBombSet),
    (0x0f, Event::AnimalsFreed),
    (0x10, Event::MetroidRoom1Empty),
    (0x11, Event::MetroidRoom2Empty),
    (0x12, Event::MetroidRoom3Empty),
    (0x13, Event::MetroidRoom4Empty),
    (0x14, Event::TourianRoomsUnset),
    (0x15, Event::LavaQuakeOutrun),
];

#[must_use]
pub fn event(number: u8) -> Option<Event> {
    EVENTS
        .iter()
        .find(|&&(known, _)| known == number)
        .map(|&(_, event)| event)
}
