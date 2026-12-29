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

impl Area {
    pub const fn region(self) -> Result<types::Area, Self> {
        match self {
            Self::Crateria => Ok(types::Area::Crateria),
            Self::Brinstar => Ok(types::Area::Brinstar),
            Self::Norfair => Ok(types::Area::Norfair),
            Self::WreckedShip => Ok(types::Area::WreckedShip),
            Self::Maridia => Ok(types::Area::Maridia),
            Self::Tourian => Ok(types::Area::Tourian),
            Self::Ceres => Ok(types::Area::Ceres),
            Self::Debug => Err(self),
        }
    }

    pub const fn from_number(value: u8) -> Result<Self, u8> {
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
    pub fn count(self) -> usize {
        usize::from(self.width).strict_mul(usize::from(self.height))
    }

    #[must_use]
    pub fn blocks_across(self) -> u16 {
        u16::from(self.width).strict_mul(16)
    }

    #[must_use]
    pub fn blocks(self) -> usize {
        self.count().strict_mul(256)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Scrollers {
    pub up: u8,
    pub down: u8,
}

pub struct EventFlag {
    pub bit: u8,
    pub event: Event,
}

pub const EVENTS: [EventFlag; 18] = [
    EventFlag {
        bit: 0x00,
        event: Event::PlanetAwake,
    },
    EventFlag {
        bit: 0x02,
        event: Event::MotherBrainTankBroken,
    },
    EventFlag {
        bit: 0x06,
        event: Event::PhantoonStatueGrey,
    },
    EventFlag {
        bit: 0x07,
        event: Event::RidleyStatueGrey,
    },
    EventFlag {
        bit: 0x08,
        event: Event::DraygonStatueGrey,
    },
    EventFlag {
        bit: 0x09,
        event: Event::KraidStatueGrey,
    },
    EventFlag {
        bit: 0x0a,
        event: Event::TourianOpen,
    },
    EventFlag {
        bit: 0x0b,
        event: Event::GlassTunnelBroken,
    },
    EventFlag {
        bit: 0x0c,
        event: Event::AcidReceded,
    },
    EventFlag {
        bit: 0x0d,
        event: Event::ShaktoolPath,
    },
    EventFlag {
        bit: 0x0e,
        event: Event::TimeBombSet,
    },
    EventFlag {
        bit: 0x0f,
        event: Event::AnimalsFreed,
    },
    EventFlag {
        bit: 0x10,
        event: Event::MetroidRoom1Empty,
    },
    EventFlag {
        bit: 0x11,
        event: Event::MetroidRoom2Empty,
    },
    EventFlag {
        bit: 0x12,
        event: Event::MetroidRoom3Empty,
    },
    EventFlag {
        bit: 0x13,
        event: Event::MetroidRoom4Empty,
    },
    EventFlag {
        bit: 0x14,
        event: Event::TourianRoomsUnset,
    },
    EventFlag {
        bit: 0x15,
        event: Event::LavaQuakeOutrun,
    },
];

#[must_use]
pub fn event(number: u8) -> Option<Event> {
    EVENTS
        .iter()
        .find(|flag| flag.bit == number)
        .map(|flag| flag.event)
}
