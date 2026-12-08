use types::serde::{Deserialize, Serialize};
use types::{Screen, ScreenKind};

pub const SCREEN_COUNT: usize = 50;

#[derive(Deserialize)]
#[serde(crate = "types::serde", rename = "ScreensSize")]
struct SavedScreensSize {
    across: u8,
    down: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(crate = "types::serde", try_from = "SavedScreensSize")]
pub struct ScreensSize {
    across: u8,
    down: u8,
}

impl ScreensSize {
    #[must_use]
    pub fn new(across: u8, down: u8) -> Option<Self> {
        let count = usize::from(across).checked_mul(usize::from(down))?;
        (across != 0 && down != 0 && count <= SCREEN_COUNT).then_some(Self { across, down })
    }

    #[must_use]
    pub const fn across(self) -> u8 {
        self.across
    }

    #[must_use]
    pub const fn down(self) -> u8 {
        self.down
    }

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

#[derive(Serialize, Deserialize)]
#[serde(crate = "types::serde", rename = "Screens")]
struct SavedScreens {
    size: ScreensSize,
    kinds: Vec<ScreenKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    crate = "types::serde",
    into = "SavedScreens",
    try_from = "SavedScreens"
)]
pub struct Screens {
    pub size: ScreensSize,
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

#[derive(Serialize, Deserialize)]
#[serde(crate = "types::serde", rename = "ScreensAtStart")]
enum SavedScreensAtStart {
    Table(Vec<ScreenKind>),
    Preset(Vec<ScreenKind>),
}

/// A room's screens at its start, the kinds only: a table of 50, or the room's own, which
/// `Screens::start` lays at the room's size.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    crate = "types::serde",
    into = "SavedScreensAtStart",
    try_from = "SavedScreensAtStart"
)]
pub enum ScreensAtStart {
    Table([ScreenKind; SCREEN_COUNT]),
    Preset(Vec<ScreenKind>),
}

impl From<ScreensAtStart> for SavedScreensAtStart {
    fn from(screens: ScreensAtStart) -> Self {
        match screens {
            ScreensAtStart::Table(kinds) => Self::Table(kinds.into()),
            ScreensAtStart::Preset(own) => Self::Preset(own),
        }
    }
}

impl TryFrom<SavedScreensAtStart> for ScreensAtStart {
    type Error = &'static str;

    fn try_from(saved: SavedScreensAtStart) -> Result<Self, Self::Error> {
        Ok(match saved {
            SavedScreensAtStart::Table(kinds) => Self::Table(
                <[ScreenKind; SCREEN_COUNT]>::try_from(kinds)
                    .map_err(|_| "a table of screens holds 50 kinds")?,
            ),
            SavedScreensAtStart::Preset(own) => Self::Preset(own),
        })
    }
}

impl ScreensAtStart {
    /// The kinds, in order: the table's 50, or the room's own.
    #[must_use]
    pub fn kinds(&self) -> &[ScreenKind] {
        match self {
            Self::Table(kinds) => kinds,
            Self::Preset(own) => own,
        }
    }
}

impl Screens {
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

    /// `RoomStart`: the screens take the room's size and its kinds at start, a table whole or
    /// the room's own with the rest kept from the room before.
    pub(crate) fn start(&mut self, size: ScreensSize, at_start: &ScreensAtStart) {
        self.size = size;
        match at_start {
            ScreensAtStart::Table(kinds) => self.kinds = *kinds,
            ScreensAtStart::Preset(own) => {
                for (slot, kind) in self.kinds.iter_mut().zip(own).take(size.count()) {
                    *slot = *kind;
                }
            }
        }
    }
}
