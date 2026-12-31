use core::num;

use super::draws::{Pieces, SlotsUsed};

const SLOTS_PER_SETTING: u16 = 16;
const SMALLEST_TABLE: u16 = 16;
const LARGEST_TABLE: u16 = 1_024;
const REFERENCE_SLOTS: u16 = 128;
const REFERENCE_TABLE: num::NonZeroU16 =
    num::NonZeroU16::new(REFERENCE_SLOTS).expect("the reference table has slots");

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(try_from = "u16")]
pub struct TableSize(num::NonZeroU16);

impl TryFrom<u16> for TableSize {
    type Error = crate::RenderContentError;

    fn try_from(slots: u16) -> Result<Self, Self::Error> {
        Self::new(slots).ok_or(crate::RenderContentError::InvalidTable)
    }
}

impl TableSize {
    pub const REFERENCE: Self = Self(REFERENCE_TABLE);

    #[must_use]
    pub const fn new(slots: u16) -> Option<Self> {
        match num::NonZeroU16::new(slots) {
            Some(size)
                if slots >= SMALLEST_TABLE
                    && slots <= LARGEST_TABLE
                    && slots.is_multiple_of(SLOTS_PER_SETTING) =>
            {
                Some(Self(size))
            }
            _ => None,
        }
    }

    #[must_use]
    pub const fn slots(self) -> u16 {
        self.0.get()
    }

    #[must_use]
    pub const fn reach(self) -> u16 {
        self.slots().strict_add(self.settings())
    }

    const fn settings(self) -> u16 {
        self.slots() / SLOTS_PER_SETTING
    }

    #[must_use]
    pub const fn can_reach_end(self, SlotsUsed(used): SlotsUsed, Pieces(pieces): Pieces) -> bool {
        used.saturating_add(pieces) >= self.slots()
    }

    #[must_use]
    pub const fn contains(self, placement: Placement) -> bool {
        match placement {
            Placement::Slot(slot) => slot.get() < self.slots(),
            Placement::Beyond(setting) => setting.get() < self.settings(),
        }
    }

    pub(super) fn wrapped(self, cursor: u16) -> u16 {
        cursor % self.0
    }

    pub(crate) const fn next(self, SlotsUsed(used): SlotsUsed) -> Next {
        if used < self.slots() {
            Next::Free(SlotIndex(used))
        } else if used < self.reach() {
            Next::PastTheEnd(SettingIndex(used.strict_sub(self.slots())))
        } else {
            Next::AtTheReach
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub slots: TableSize,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        slots: TableSize::REFERENCE,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlotIndex(pub(crate) u16);

impl SlotIndex {
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SettingIndex(u16);

impl SettingIndex {
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Slot(SlotIndex),
    Beyond(SettingIndex),
}

impl Placement {
    #[must_use]
    pub const fn slot(self) -> Option<SlotIndex> {
        match self {
            Self::Slot(slot) => Some(slot),
            Self::Beyond(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Free(SlotIndex),
    PastTheEnd(SettingIndex),
    AtTheReach,
}
