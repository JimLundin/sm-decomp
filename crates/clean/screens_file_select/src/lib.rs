#![cfg(not(doctest))]
//! The screens-file-select model, built from its behaviour spec alone.
//!
//! File select's main menu, one frame end at a time: black while it loads, the menu fading in,
//! the cursor moved with Up and Down, a file chosen with A or Start and its helmet turning, and
//! the menu fading out as the options menu begins. Its State is `types::file_select`'s
//! `FileSelectState`. `begin_after_title` begins it on the frame end after the title hands on;
//! `frame_end` steps it from then on. Both take the shared `types::FrameEnd`: the frames finished
//! by the frame end, none, one or two, each with the controller's buttons just pressed as it
//! began. They read the slots from the caller's `SaveMemory`, and report, for each finished
//! frame, the sounds asked for and whether its frame of work goes on.

mod begin;
mod catalogue;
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
pub use catalogue::{Behaviour, BehaviourId, behaviour, catalogue};
pub use frame::frame_end;
pub use input::SaveMemory;
pub use report::{FrameOfWork, FrameReport, MenuSound, Unsupported};
pub use rules::Rules;
