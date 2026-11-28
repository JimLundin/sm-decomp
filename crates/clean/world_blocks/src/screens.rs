//! The room's screens (spec §1): the 50 screens the camera reads, the room's own `w × h` grid
//! first, row by row, then the run after the room's last screen to the 50th (world-camera's
//! `BelowTheRoom`). A scroll cell's run sets them (`ScrollCells`) and a room's start gives them
//! their kinds (`RoomStart`).

use types::serde::{Deserialize, Serialize};
use types::{Screen, ScreenKind};

/// How many screens the room holds, its own and the run after them: 50.
pub const SCREEN_COUNT: usize = 50;

/// The room's size in screens as it is saved, which loads only through `ScreensSize::new`.
#[derive(Deserialize)]
#[serde(crate = "types::serde", rename = "ScreensSize")]
struct SavedScreensSize {
    /// Screens across.
    across: u8,
    /// Screens down.
    down: u8,
}

/// The room's size in screens: `across` by `down`, each 1 or more, at most 50 screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde", try_from = "SavedScreensSize")]
pub struct ScreensSize {
    /// Screens across, 1 or more.
    across: u8,
    /// Screens down, 1 or more.
    down: u8,
}

impl ScreensSize {
    /// The size `across` by `down`, if both are 1 or more and the grid holds at most 50 screens.
    #[must_use]
    pub fn new(across: u8, down: u8) -> Option<Self> {
        let count = usize::from(across).checked_mul(usize::from(down))?;
        (across != 0 && down != 0 && count <= SCREEN_COUNT).then_some(Self { across, down })
    }

    /// Screens across.
    #[must_use]
    pub const fn across(self) -> u8 {
        self.across
    }

    /// Screens down.
    #[must_use]
    pub const fn down(self) -> u8 {
        self.down
    }

    /// How many screens the room's own grid holds, `across × down`.
    fn count(self) -> usize {
        usize::from(self.across).saturating_mul(usize::from(self.down))
    }
}

impl TryFrom<SavedScreensSize> for ScreensSize {
    type Error = &'static str;

    fn try_from(saved: SavedScreensSize) -> Result<Self, Self::Error> {
        Self::new(saved.across, saved.down)
            .ok_or("a room is 1 or more screens across and down, at most 50 screens")
    }
}

/// The room's screens as they are saved: its size, and its 50 screens' kinds as a list, which
/// loads only when it holds 50.
#[derive(Serialize, Deserialize)]
#[serde(crate = "types::serde", rename = "Screens")]
struct SavedScreens {
    /// The room's size in screens.
    size: ScreensSize,
    /// The 50 screens' kinds.
    kinds: Vec<ScreenKind>,
}

/// The room's 50 screens, and the size of its own grid among them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    crate = "types::serde",
    into = "SavedScreens",
    try_from = "SavedScreens"
)]
pub struct Screens {
    /// The room's size in screens.
    pub size: ScreensSize,
    /// The 50 screens' kinds: the room's own row by row, then the run after them.
    pub kinds: [ScreenKind; SCREEN_COUNT],
}

impl From<Screens> for SavedScreens {
    fn from(screens: Screens) -> Self {
        Self {
            size: screens.size,
            kinds: screens.kinds.into(),
        }
    }
}

impl TryFrom<SavedScreens> for Screens {
    type Error = &'static str;

    fn try_from(saved: SavedScreens) -> Result<Self, Self::Error> {
        let kinds = <[ScreenKind; SCREEN_COUNT]>::try_from(saved.kinds)
            .map_err(|_| "a room holds 50 screens")?;
        Ok(Self {
            size: saved.size,
            kinds,
        })
    }
}

/// The room's screens as a room starts (spec §1.3, `RoomStart`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreensAtStart {
    /// A table of all 50 screens, the room's own and the run after them.
    Table {
        /// The room's size in screens.
        size: ScreensSize,
        /// The 50 screens' kinds.
        kinds: [ScreenKind; SCREEN_COUNT],
    },
    /// A preset room: its own `across × down` screens alone, row by row.
    Preset {
        /// The room's size in screens.
        size: ScreensSize,
        /// Its own screens' kinds.
        own: Vec<ScreenKind>,
    },
}

impl Screens {
    /// `ScrollCells`: `screen` takes `kind`. A screen counts along the camera's grid, `across`
    /// screens a row, so a screen below the room's own lies in the run after them; one right of
    /// the grid, or past the 50th, is no screen and changes nothing.
    pub(crate) fn set(&mut self, screen: Screen, kind: ScreenKind) {
        let across = usize::from(self.size.across);
        let x = usize::from(screen.x);
        if x >= across {
            return;
        }
        let count = usize::from(screen.y)
            .checked_mul(across)
            .and_then(|row| row.checked_add(x));
        if let Some(slot) = count.and_then(|count| self.kinds.get_mut(count)) {
            *slot = kind;
        }
    }

    /// `RoomStart`: a room whose screens come as a table takes all 50 of the table's kinds, the
    /// run after its own included; a preset room's own `across × down` screens take their kinds,
    /// and the screens after them, to the 50th, keep the kinds the last room left.
    pub(crate) fn start(&mut self, at_start: &ScreensAtStart) {
        match at_start {
            ScreensAtStart::Table { size, kinds } => {
                self.size = *size;
                self.kinds = *kinds;
            }
            ScreensAtStart::Preset { size, own } => {
                self.size = *size;
                for (slot, kind) in self.kinds.iter_mut().zip(own).take(size.count()) {
                    *slot = *kind;
                }
            }
        }
    }
}
