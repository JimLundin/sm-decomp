#![cfg(not(doctest))]

mod frame;
mod table;

pub use frame::{Drawn, HiddenSlots, PastTheReach, begin_frame, draw, finish_frame};
pub use table::{Placement, Rules, SettingIndex, SlotIndex, TableSize};
