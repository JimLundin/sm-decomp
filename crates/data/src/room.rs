//! Room records and values used by the engine's encoders.

use serde::{Deserialize, Serialize};
pub use types::{BossKind, Event, Set};

use crate::address::RomAddress;

/// Room headers are named by an offset in this bank.
pub const ROOM_BANK: u8 = 0x8f;

/// A room's stable key: its header's ROM address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoomKey(pub RomAddress);

impl RoomKey {
    /// The Morph Ball Room.
    pub const MORPH_BALL_ROOM: Self = Self::from_room_pointer(0x9e9f);

    /// The room whose header the original's 16-bit room pointer names.
    #[must_use]
    pub const fn from_room_pointer(pointer: u16) -> Self {
        Self(RomAddress::new(ROOM_BANK, pointer))
    }

    /// The original's 16-bit room pointer for this room, if its header is in the room bank.
    #[must_use]
    pub fn room_pointer(self) -> Option<u16> {
        (self.0.bank == ROOM_BANK).then_some(self.0.offset)
    }
}

/// The map area a room is in.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub enum Area {
    /// Area 0.
    #[default]
    Crateria,
    /// Area 1.
    Brinstar,
    /// Area 2.
    Norfair,
    /// Area 3.
    WreckedShip,
    /// Area 4.
    Maridia,
    /// Area 5.
    Tourian,
    /// Area 6.
    Ceres,
    /// Area 7, the debug rooms.
    Debug,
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

/// A position on the area map, in map cells.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MapPosition {
    /// The room's left column.
    pub x: u8,
    /// The room's top row.
    pub y: u8,
}

/// A room's size in screens of 16 by 16 blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Screens {
    /// Screens across.
    pub width: u8,
    /// Screens down.
    pub height: u8,
}

impl Screens {
    /// Blocks across: 16 per screen.
    #[must_use]
    pub fn blocks_across(self) -> u16 {
        u16::from(self.width).wrapping_mul(16)
    }

    /// Blocks in the room: 256 per screen.
    #[must_use]
    pub fn blocks(self) -> usize {
        usize::from(self.width)
            .wrapping_mul(usize::from(self.height))
            .wrapping_mul(256)
    }
}

/// The header's vertical scrollers, as the original stores them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scrollers {
    /// The up scroller.
    pub up: u8,
    /// The down scroller.
    pub down: u8,
}

/// The events by the numbers the original gives them.
///
/// A number is the event's bit in the event flags and the operand of the event state
/// condition. Events 3 to 5 count the zebetites destroyed; 1 and 16h to 3Fh have no meaning.
// The event flags are `$7E:D820` (`$80:81FA`), the condition `$8F:E612`, the zebetites' count
// `$A6:FCAA`.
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

/// The event the original numbers `number`, if it names one.
#[must_use]
pub fn event(number: u8) -> Option<Event> {
    EVENTS
        .iter()
        .find_map(|&(known, event)| (known == number).then_some(event))
}
