use serde::{Deserialize, Serialize};
use types::room_cell::{DoorMark, DoorPlace, RoomMarkFlag};

pub mod cell;
pub mod slope;

const TILE_NUMBER: u16 = 0x03ff;
const X_FLIP: u16 = 0x0400;
const Y_FLIP: u16 = 0x0800;
const TYPE_SHIFT: u16 = 12;
const DOOR_FLAG: u8 = 0x80;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TileNumber(pub u16);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AxisFlip {
    Normal,
    Reversed,
}

impl AxisFlip {
    #[must_use]
    pub const fn from_mask(masked: u16) -> Self {
        if masked == 0 {
            Self::Normal
        } else {
            Self::Reversed
        }
    }

    #[must_use]
    pub const fn is_reversed(self) -> bool {
        matches!(self, Self::Reversed)
    }

    #[must_use]
    pub const fn mask(self, bit: u16) -> u16 {
        match self {
            Self::Normal => 0,
            Self::Reversed => bit,
        }
    }

    const fn opposite(self) -> Self {
        match self {
            Self::Normal => Self::Reversed,
            Self::Reversed => Self::Normal,
        }
    }

    #[must_use]
    pub const fn combined(self, other: Self) -> Self {
        match self {
            Self::Normal => other,
            Self::Reversed => other.opposite(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Tile {
    pub number: TileNumber,
    pub x_flip: AxisFlip,
    pub y_flip: AxisFlip,
}

impl Default for Tile {
    fn default() -> Self {
        Self {
            number: TileNumber::default(),
            x_flip: AxisFlip::Normal,
            y_flip: AxisFlip::Normal,
        }
    }
}

impl Tile {
    #[must_use]
    pub const fn from_word(word: u16) -> Self {
        Self {
            number: TileNumber(word & TILE_NUMBER),
            x_flip: AxisFlip::from_mask(word & X_FLIP),
            y_flip: AxisFlip::from_mask(word & Y_FLIP),
        }
    }

    #[must_use]
    pub const fn word(self) -> u16 {
        let TileNumber(number) = self.number;
        (number & TILE_NUMBER) | self.x_flip.mask(X_FLIP) | self.y_flip.mask(Y_FLIP)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Bts(pub u8);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Slope {
    pub shape: u16,
    pub bit5: RoomMarkFlag,
    pub x_flip: AxisFlip,
    pub y_flip: AxisFlip,
}

impl Default for Slope {
    fn default() -> Self {
        Self {
            shape: 0,
            bit5: RoomMarkFlag::Clear,
            x_flip: AxisFlip::Normal,
            y_flip: AxisFlip::Normal,
        }
    }
}

impl Slope {
    const SHAPE: u8 = 0x1f;
    const BIT5: u8 = 0x20;
    const X_FLIP: u8 = 0x40;
    const Y_FLIP: u8 = 0x80;

    const fn from_bts(bts: u8) -> Self {
        Self {
            shape: u16::from_le_bytes([bts & Self::SHAPE, 0]),
            bit5: if bts & Self::BIT5 != 0 {
                RoomMarkFlag::Set
            } else {
                RoomMarkFlag::Clear
            },
            x_flip: AxisFlip::from_mask(u16::from_le_bytes([bts & Self::X_FLIP, 0])),
            y_flip: AxisFlip::from_mask(u16::from_le_bytes([bts & Self::Y_FLIP, 0])),
        }
    }

    #[must_use]
    pub const fn packed(shape: u16, flip: types::Flip, bit5: RoomMarkFlag) -> Self {
        let flipped = cell::flips(flip);
        Self {
            shape,
            bit5,
            x_flip: flipped.x,
            y_flip: flipped.y,
        }
    }

    #[must_use]
    pub const fn flip(self) -> types::Flip {
        cell::flip(self.x_flip, self.y_flip)
    }

    fn cartridge_bts(self) -> Option<u8> {
        let shape = u8::try_from(self.shape)
            .ok()
            .filter(|&shape| shape <= Self::SHAPE)?;
        let bit5 = match self.bit5 {
            RoomMarkFlag::Clear => 0,
            RoomMarkFlag::Set => Self::BIT5,
        };
        let x_flip = if self.x_flip.is_reversed() {
            Self::X_FLIP
        } else {
            0
        };
        let y_flip = if self.y_flip.is_reversed() {
            Self::Y_FLIP
        } else {
            0
        };
        Some(shape | bit5 | x_flip | y_flip)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Offset(pub i8);

pub(crate) fn door_bts(mark: DoorMark) -> Option<u8> {
    let DoorPlace(door) = mark.door;
    let place = u8::try_from(door).ok().filter(|&place| place < DOOR_FLAG)?;
    let flag = match mark.flag {
        RoomMarkFlag::Clear => 0,
        RoomMarkFlag::Set => DOOR_FLAG,
    };
    Some(place | flag)
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlmChoice {
    Common(u8),
    Area(u8),
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BombableBts {
    Plm(u8),
    Inert(u8),
}

const HIGH_BIT: u8 = 0x80;

impl PlmChoice {
    const fn from_bts(bts: u8) -> Self {
        if bts & HIGH_BIT == 0 {
            Self::Common(bts)
        } else {
            Self::Area(bts & !HIGH_BIT)
        }
    }

    const fn bts(self) -> u8 {
        match self {
            Self::Common(index) => index & !HIGH_BIT,
            Self::Area(index) => index | HIGH_BIT,
        }
    }
}

impl BombableBts {
    const fn from_bts(bts: u8) -> Self {
        if bts & HIGH_BIT == 0 {
            Self::Plm(bts)
        } else {
            Self::Inert(bts & !HIGH_BIT)
        }
    }

    const fn bts(self) -> u8 {
        match self {
            Self::Plm(index) => index & !HIGH_BIT,
            Self::Inert(bits) => bits | HIGH_BIT,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Air(Bts),
    Slope(Slope),
    SpikeAir(Bts),
    SpecialAir(Bts),
    ShootableAir(PlmChoice),
    HorizontalExtension(Offset),
    UnusedAir(Bts),
    BombableAir(BombableBts),
    Solid(Bts),
    Door(DoorMark),
    Spike(Bts),
    Special(PlmChoice),
    Shootable(PlmChoice),
    VerticalExtension(Offset),
    Grapple(Bts),
    Bombable(BombableBts),
}

impl Default for BlockKind {
    fn default() -> Self {
        Self::Air(Bts::default())
    }
}

impl BlockKind {
    #[must_use]
    pub const fn new(nybble: u8, bts: u8) -> Self {
        let raw = Bts(bts);
        let offset = Offset(i8::from_le_bytes([bts]));
        match nybble & 0x0f {
            0x0 => Self::Air(raw),
            0x1 => Self::Slope(Slope::from_bts(bts)),
            0x2 => Self::SpikeAir(raw),
            0x3 => Self::SpecialAir(raw),
            0x4 => Self::ShootableAir(PlmChoice::from_bts(bts)),
            0x5 => Self::HorizontalExtension(offset),
            0x6 => Self::UnusedAir(raw),
            0x7 => Self::BombableAir(BombableBts::from_bts(bts)),
            0x8 => Self::Solid(raw),
            0x9 => Self::Door(DoorMark {
                door: DoorPlace(u16::from_le_bytes([bts & !DOOR_FLAG, 0])),
                flag: if bts & DOOR_FLAG == 0 {
                    RoomMarkFlag::Clear
                } else {
                    RoomMarkFlag::Set
                },
            }),
            0xa => Self::Spike(raw),
            0xb => Self::Special(PlmChoice::from_bts(bts)),
            0xc => Self::Shootable(PlmChoice::from_bts(bts)),
            0xd => Self::VerticalExtension(offset),
            0xe => Self::Grapple(raw),
            _ => Self::Bombable(BombableBts::from_bts(bts)),
        }
    }

    #[must_use]
    pub const fn nybble(self) -> u8 {
        match self {
            Self::Air(_) => 0x0,
            Self::Slope(_) => 0x1,
            Self::SpikeAir(_) => 0x2,
            Self::SpecialAir(_) => 0x3,
            Self::ShootableAir(_) => 0x4,
            Self::HorizontalExtension(_) => 0x5,
            Self::UnusedAir(_) => 0x6,
            Self::BombableAir(_) => 0x7,
            Self::Solid(_) => 0x8,
            Self::Door(_) => 0x9,
            Self::Spike(_) => 0xa,
            Self::Special(_) => 0xb,
            Self::Shootable(_) => 0xc,
            Self::VerticalExtension(_) => 0xd,
            Self::Grapple(_) => 0xe,
            Self::Bombable(_) => 0xf,
        }
    }

    #[must_use]
    pub fn cartridge_bts(self) -> Option<u8> {
        match self {
            Self::Air(Bts(raw))
            | Self::SpikeAir(Bts(raw))
            | Self::SpecialAir(Bts(raw))
            | Self::UnusedAir(Bts(raw))
            | Self::Solid(Bts(raw))
            | Self::Spike(Bts(raw))
            | Self::Grapple(Bts(raw)) => Some(raw),
            Self::Slope(slope) => slope.cartridge_bts(),
            Self::ShootableAir(choice) | Self::Special(choice) | Self::Shootable(choice) => {
                Some(choice.bts())
            }
            Self::HorizontalExtension(Offset(offset)) | Self::VerticalExtension(Offset(offset)) => {
                let [byte] = offset.to_le_bytes();
                Some(byte)
            }
            Self::BombableAir(bombable) | Self::Bombable(bombable) => Some(bombable.bts()),
            Self::Door(door) => door_bts(door),
        }
    }

    #[must_use]
    pub const fn slope(self) -> Option<Slope> {
        match self {
            Self::Slope(slope) => Some(slope),
            Self::Air(_)
            | Self::SpikeAir(_)
            | Self::SpecialAir(_)
            | Self::ShootableAir(_)
            | Self::HorizontalExtension(_)
            | Self::UnusedAir(_)
            | Self::BombableAir(_)
            | Self::Solid(_)
            | Self::Door(_)
            | Self::Spike(_)
            | Self::Special(_)
            | Self::Shootable(_)
            | Self::VerticalExtension(_)
            | Self::Grapple(_)
            | Self::Bombable(_) => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Block {
    pub kind: BlockKind,
    pub tile: Tile,
}

impl Block {
    #[must_use]
    pub const fn new(word: u16, bts: u8) -> Self {
        let [nybble, _] = (word >> TYPE_SHIFT).to_le_bytes();
        Self {
            kind: BlockKind::new(nybble, bts),
            tile: Tile::from_word(word),
        }
    }

    #[must_use]
    pub fn word(self) -> u16 {
        self.tile.word() | (u16::from(self.kind.nybble()) << TYPE_SHIFT)
    }

    pub const fn retype(&mut self, kind: BlockKind) {
        self.kind = kind;
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Layer2Block {
    pub tile: Tile,
    pub unread: u8,
}

impl Layer2Block {
    #[must_use]
    pub const fn from_word(word: u16) -> Self {
        let [unread, _] = (word >> TYPE_SHIFT).to_le_bytes();
        Self {
            tile: Tile::from_word(word),
            unread,
        }
    }

    #[must_use]
    pub fn word(self) -> u16 {
        self.tile.word() | (u16::from(self.unread) << TYPE_SHIFT)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollArea {
    Red,
    Blue,
    Green,
    Unknown(u8),
}

impl ScrollArea {
    #[must_use]
    pub const fn screen(self) -> types::ScreenKind {
        match self {
            Self::Red => types::ScreenKind::Closed,
            Self::Blue => types::ScreenKind::Short,
            Self::Green | Self::Unknown(_) => types::ScreenKind::Open,
        }
    }
}

impl From<u8> for ScrollArea {
    fn from(value: u8) -> Self {
        match value {
            0 => Self::Red,
            1 => Self::Blue,
            2 => Self::Green,
            other => Self::Unknown(other),
        }
    }
}

impl From<ScrollArea> for u8 {
    fn from(area: ScrollArea) -> Self {
        match area {
            ScrollArea::Red => 0,
            ScrollArea::Blue => 1,
            ScrollArea::Green => 2,
            ScrollArea::Unknown(value) => value,
        }
    }
}

pub const SCROLL_TABLE_BYTES: usize = 0x32;

#[cfg(test)]
mod tests;
