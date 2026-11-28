//! The frame's sprite table: its size, its slots and where a piece can land.

use core::num;

use types::sprite_budget::SlotsUsed;

/// Spec: `PastTheEndLandsBeyond`. Each position of the table's size settings holds the size and
/// far-right placement of sixteen slots; a table's slots come in whole sixteens.
const SLOTS_PER_SETTING: u16 = 16;
/// Spec: `WrappingDrawTakesTheNextSlots`. The smallest table, 16 slots.
const SMALLEST_TABLE: u16 = 16;
/// Spec: `WrappingDrawTakesTheNextSlots`. The largest table, 1,024 slots.
const LARGEST_TABLE: u16 = 1_024;
/// Spec: `WrappingDrawTakesTheNextSlots`. The reference table's slots, 128.
const REFERENCE_SLOTS: u16 = 128;
/// The reference table's slots, as a table's count of slots, which is never 0.
const REFERENCE_TABLE: num::NonZeroU16 =
    num::NonZeroU16::new(REFERENCE_SLOTS).expect("the reference table has slots");

/// The `slots` rule: the frame's sprite table's count of slots, a multiple of 16 from 16 to
/// 1,024.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableSize(num::NonZeroU16);

impl TableSize {
    /// The reference game's table, 128 slots.
    pub const REFERENCE: Self = Self(REFERENCE_TABLE);

    /// The table of this many slots, if it is one (a multiple of 16 from 16 to 1,024).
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

    /// Its slots, `S`.
    #[must_use]
    pub const fn slots(self) -> u16 {
        self.0.get()
    }

    /// Spec: `PastTheReachRefused`. The table's reach, `R = S + S div 16`: one count past the
    /// end for each position of the size settings.
    #[must_use]
    pub const fn reach(self) -> u16 {
        self.slots().strict_add(self.slots() / SLOTS_PER_SETTING)
    }

    /// Spec: `WrappingDrawWraps`. The slot `ahead` places on from the slots used so far, going
    /// on from the table's first slot once it passes the last: `(u + ahead) mod S`.
    #[must_use]
    pub(crate) fn wrapped(self, used: SlotsUsed, ahead: u16) -> SlotIndex {
        let from = used.0 % self.0;
        SlotIndex(from.strict_add(ahead % self.0) % self.0)
    }

    /// Where the next piece goes, with the slots used so far.
    pub(crate) const fn next(self, used: SlotsUsed) -> Next {
        if used.0 < self.slots() {
            Next::Free(SlotIndex(used.0))
        } else if used.0 < self.reach() {
            Next::PastTheEnd(SettingIndex(used.0.strict_sub(self.slots())))
        } else {
            Next::AtTheReach
        }
    }
}

/// The table's rules: the reference profile holds the spec's vanilla values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// The table's slots, `S`.
    pub slots: TableSize,
}

impl Rules {
    /// The reference game's rules.
    pub const REFERENCE: Self = Self {
        slots: TableSize::REFERENCE,
    };
}

/// A slot of the table, from 0 to `S - 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlotIndex(pub(crate) u16);

impl SlotIndex {
    /// Its number from the table's first slot.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// A position of the table's size settings, from 0 to `S div 16 - 1`: position `k` holds the
/// size and far-right placement of the sprites in slots `16k` to `16k + 15`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SettingIndex(u16);

impl SettingIndex {
    /// Its number from the settings' first position.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// Where one piece of a draw goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// Shown as the sprite in this slot.
    Slot(SlotIndex),
    /// Spec: `PastTheEndLandsBeyond`. Not shown as a sprite: it lands in the table's size
    /// settings at this position, so the sixteen sprites it covers can change size or move.
    Beyond(SettingIndex),
}

/// Where the next piece goes, read from the slots used so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// The table has free slots, this the first of them.
    Free(SlotIndex),
    /// The table is full; a piece lands at this position of the size settings.
    PastTheEnd(SettingIndex),
    /// The table's reach is used up. The State's range ends at the reach; a count past it is
    /// answered as the reach itself.
    AtTheReach,
}
