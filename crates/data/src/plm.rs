use crate::level::{BlockKind, Offset, ScrollArea};
use serde::{Deserialize, Serialize};

pub const SCROLL: u16 = 0xb703;
pub const RIGHT_EXTENSION: u16 = 0xb63b;
pub const LEFT_EXTENSION: u16 = 0xb63f;
pub const DOWN_EXTENSION: u16 = 0xb643;
pub const UP_EXTENSION: u16 = 0xb647;
pub const MORPH_BALL: u16 = 0xef23;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Extension {
    #[default]
    Right,
    Left,
    Down,
    Up,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ItemPlm {
    #[default]
    MorphBall,
}

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct ScrollChangesId(pub u16);

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScrollChange {
    pub screen: u8,
    pub area: ScrollArea,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlmKind {
    Scroll(ScrollChangesId),
    Extension(Extension),
    Item(ItemPlm, u16),
    Unmodelled { id: u16, argument: u16 },
}

impl PlmKind {
    #[must_use]
    pub const fn id(self) -> u16 {
        match self {
            Self::Scroll(_) => SCROLL,
            Self::Extension(Extension::Right) => RIGHT_EXTENSION,
            Self::Extension(Extension::Left) => LEFT_EXTENSION,
            Self::Extension(Extension::Down) => DOWN_EXTENSION,
            Self::Extension(Extension::Up) => UP_EXTENSION,
            Self::Item(ItemPlm::MorphBall, _) => MORPH_BALL,
            Self::Unmodelled { id, .. } => id,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlmEntry {
    pub kind: PlmKind,
    pub x: u8,
    pub y: u8,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct PlmPopulation {
    pub entries: Vec<PlmEntry>,
    pub scroll_changes: Vec<Vec<ScrollChange>>,
}

impl From<Extension> for BlockKind {
    fn from(extension: Extension) -> Self {
        match extension {
            Extension::Right => Self::HorizontalExtension(Offset(-1)),
            Extension::Left => Self::HorizontalExtension(Offset(1)),
            Extension::Down => Self::VerticalExtension(Offset(-1)),
            Extension::Up => Self::VerticalExtension(Offset(1)),
        }
    }
}

impl PlmPopulation {
    #[must_use]
    pub fn changes(&self, id: ScrollChangesId) -> Option<&[ScrollChange]> {
        self.scroll_changes
            .get(usize::from(id.0))
            .map(Vec::as_slice)
    }
}
