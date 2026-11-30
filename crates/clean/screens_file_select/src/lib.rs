#![cfg(not(doctest))]

mod begin;
mod choosing;
mod confirming;
mod cursor;
mod fade;
mod frame;
mod input;
mod load;
mod report;
mod rules;

pub use begin::{Beginning, begin_after_title};
pub use frame::frame_end;
pub use input::SaveMemory;
pub use report::{FrameOfWork, FrameReport, MenuSound, Unsupported};
pub use rules::Rules;
