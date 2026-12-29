use serde::{Deserialize, Serialize};
use types::{Screen, ScreenKind};

use crate::inputs::ScreenChange;

pub const SCREEN_COUNT: usize = 50;

#[derive(Deserialize)]
#[serde(rename = "ScreensSize")]
struct SavedScreensSize {
    across: u8,
    down: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SavedScreensSize")]
pub struct ScreensSize {
    across: u8,
    down: u8,
}

impl ScreensSize {
    #[must_use]
    pub fn new(across: u8, down: u8) -> Option<Self> {
        let count = usize::from(across).checked_mul(usize::from(down))?;
        if across != 0 && down != 0 && count <= SCREEN_COUNT {
            Some(Self { across, down })
        } else {
            None
        }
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

const SIZE_REFUSAL: &str = "a room is 1 or more screens across and down, at most 50 screens";

impl TryFrom<SavedScreensSize> for ScreensSize {
    type Error = String;

    fn try_from(saved: SavedScreensSize) -> Result<Self, Self::Error> {
        Self::new(saved.across, saved.down).ok_or_else(|| SIZE_REFUSAL.to_owned())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "Screens")]
struct SavedScreens {
    size: ScreensSize,
    kinds: Vec<ScreenKind>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "SavedScreens", try_from = "SavedScreens")]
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
    type Error = String;

    fn try_from(saved: SavedScreens) -> Result<Self, Self::Error> {
        let kinds: [ScreenKind; SCREEN_COUNT] = saved
            .kinds
            .try_into()
            .map_err(|_| "a room holds 50 screens".to_owned())?;
        Ok(Self {
            size: saved.size,
            kinds,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "ScreensAtStart")]
enum SavedScreensAtStart {
    Table(Vec<ScreenKind>),
    Preset(Vec<ScreenKind>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "SavedScreensAtStart", try_from = "SavedScreensAtStart")]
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
    type Error = String;

    fn try_from(saved: SavedScreensAtStart) -> Result<Self, Self::Error> {
        Ok(match saved {
            SavedScreensAtStart::Table(kinds) => Self::Table(
                kinds
                    .try_into()
                    .map_err(|_| "a table of screens holds 50 kinds".to_owned())?,
            ),
            SavedScreensAtStart::Preset(own) => Self::Preset(own),
        })
    }
}

impl ScreensAtStart {
    #[must_use]
    pub fn kinds(&self) -> &[ScreenKind] {
        match self {
            Self::Table(kinds) => kinds,
            Self::Preset(own) => own,
        }
    }
}

impl Screens {
    #[must_use]
    pub fn at_room_start(
        size: ScreensSize,
        at_start: &ScreensAtStart,
        preceding: Option<&Self>,
    ) -> Self {
        match at_start {
            &ScreensAtStart::Table(kinds) => Self { size, kinds },
            ScreensAtStart::Preset(own) => Self::with_preset(size, own, preceding),
        }
    }

    fn with_preset(size: ScreensSize, own: &[ScreenKind], preceding: Option<&Self>) -> Self {
        let mut kinds: [ScreenKind; SCREEN_COUNT] = std::array::repeat(ScreenKind::Closed);
        if let Some(screens) = preceding {
            kinds.copy_from_slice(&screens.kinds);
        }
        let preset = own.get(..size.count()).unwrap_or(own);
        if let Some(dest) = kinds.get_mut(..preset.len()) {
            dest.copy_from_slice(preset);
        }
        Self { size, kinds }
    }

    pub(crate) fn apply(&mut self, changes: &[ScreenChange]) {
        for change in changes {
            self.set(change.screen, change.becomes);
        }
    }

    pub(crate) fn set(&mut self, screen: Screen, kind: ScreenKind) {
        let across = usize::from(self.size.across);
        let row_start = usize::from(screen.y).checked_mul(across);
        let column = Some(usize::from(screen.x)).filter(|&column| column < across);
        let count = column.and_then(|x| row_start?.checked_add(x));
        if let Some(slot) = count.and_then(|index| self.kinds.get_mut(index)) {
            *slot = kind;
        }
    }
}
