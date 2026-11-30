#![cfg(not(doctest))]

mod boot;
mod choice;
mod files;
mod format;
mod frames;
mod menu;
mod read;
mod route;
mod selection;
mod write;

pub use boot::BootReport;
pub use choice::{ChoiceProgress, ChoiceStage, StartData};
pub use files::{Refusal, SaveFiles};
pub use format::SaveFormat;
pub use frames::{FileSelectFrame, FlightFrame, FrameOfWork, SaveWork};
pub use menu::MenuReport;
pub use read::{
    EMPTY_FILE_AREA, EMPTY_FILE_STATION, FileSummary, ReadOutcome, ReadReceipt, integrity_pair,
};
pub use route::file_begins;
pub use selection::{initial_cursor, selection_of, slot_number};
pub use write::{SaveCut, WriteStage};
