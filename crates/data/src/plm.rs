//! Room PLM populations and their typed entries.

use crate::level::{BlockKind, Offset, ScrollArea};
use serde::{Deserialize, Serialize};

/// The scroll trigger's slot designation.
// `$84:B703`, the scroll PLM: setup `$84:B371`, instruction list `$84:AF86`.
pub const SCROLL: u16 = 0xb703;
/// The rightwards extension's slot designation.
// `$84:B63B`, the rightwards extension: setup `$84:B33A`.
pub const RIGHT_EXTENSION: u16 = 0xb63b;
/// The leftwards extension's slot designation.
// `$84:B63F`, the leftwards extension: setup `$84:B345`.
pub const LEFT_EXTENSION: u16 = 0xb63f;
/// The downwards extension's slot designation.
// `$84:B643`, the downwards extension: setup `$84:B350`.
pub const DOWN_EXTENSION: u16 = 0xb643;
/// The upwards extension's slot designation.
// `$84:B647`, the upwards extension: setup `$84:B35B`.
pub const UP_EXTENSION: u16 = 0xb647;
/// The Morph Ball pickup's slot designation.
// `$84:EF23`, the Morph Ball: setup `$84:EE64`, instruction list `$84:E3EF`.
pub const MORPH_BALL: u16 = 0xef23;

/// Which way an extension block points to the block it extends, and the BTS its setup
/// writes: a horizontal extension (`$5`) or a vertical one (`$D`), offset 1 or -1.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Extension {
    /// Horizontal, BTS 0xFF, the block to the left.
    #[default]
    Right,
    /// Horizontal, BTS 1, the block to the right.
    Left,
    /// Vertical, BTS 0xFF, the block above.
    Down,
    /// Vertical, BTS 1, the block below.
    Up,
}

/// An item PLM.
// open: the other items join with the rooms that place them; the Morph Ball's pickup is C12.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ItemPlm {
    /// The Morph Ball's pickup.
    #[default]
    MorphBall,
}

/// A scroll change list in a room state's [`PlmPopulation`]: its place in `scroll_changes`.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct ScrollChangesId(pub u16);

/// One scroll change: screen `screen`'s scroll area becomes `area`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScrollChange {
    /// The screen, row-major.
    pub screen: u8,
    /// Its new scroll area.
    pub area: ScrollArea,
}

/// What a population entry spawns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlmKind {
    /// The scroll PLM, with the changes Samus touching it makes.
    Scroll(ScrollChangesId),
    /// An extension block.
    Extension(Extension),
    /// An item, with its collected bit's index (the room argument).
    Item(ItemPlm, u16),
    /// A PLM slice 0 doesn't run, by its ID and its room argument: the Morph Ball Room's
    /// Zebes-awake state places one (`$84:C848`), which slice 0 never loads.
    // open: each joins as a kind with the room that runs it.
    Unmodelled {
        /// Its ID.
        id: u16,
        /// Its room argument.
        argument: u16,
    },
}

impl PlmKind {
    /// The PLM ID the original keeps in the slot.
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

/// A population entry: a PLM and its block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlmEntry {
    /// What it spawns.
    pub kind: PlmKind,
    /// The block's column.
    pub x: u8,
    /// The block's row.
    pub y: u8,
}

/// A room state's PLM population, in spawn order, and the scroll changes its scroll PLMs
/// make.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlmPopulation {
    /// The entries, in the original's order.
    pub entries: Vec<PlmEntry>,
    /// Each distinct scroll change list, first named first.
    pub scroll_changes: Vec<Vec<ScrollChange>>,
}

impl From<Extension> for BlockKind {
    /// The block an extension's setup writes on its own block.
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
    /// The changes `id` names.
    #[must_use]
    pub fn changes(&self, id: ScrollChangesId) -> Option<&[ScrollChange]> {
        self.scroll_changes
            .get(usize::from(id.0))
            .map(Vec::as_slice)
    }
}
