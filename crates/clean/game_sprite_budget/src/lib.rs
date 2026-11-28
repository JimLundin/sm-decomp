#![cfg(not(doctest))]
//! The sprite budget: where each sprite a frame draws goes in the frame's sprite table, in the
//! order the frame draws them, and which slots show nothing once the frame's drawing ends.
//!
//! A frame begins with every slot free ([`begin_frame`]). Each draw then takes the table's next
//! slots by its placing ([`draw`]): a wrapping picture runs on from the table's start, a capped
//! one stops at the table's end, and a lone sprite takes one slot, or lands past the table's
//! end once it is full. The frame's end hides the slots no draw reached ([`finish_frame`]). The
//! slots used so far, [`types::sprite_budget::SlotsUsed`], are the only State.

mod catalogue;
mod frame;
mod table;

pub use catalogue::{Behaviour, BehaviourId, catalogue};
pub use frame::{Drawn, HiddenSlots, PastTheReach, begin_frame, draw, finish_frame};
pub use table::{Placement, Rules, SettingIndex, SlotIndex, TableSize};
