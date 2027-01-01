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
mod state;
mod write;

pub use boot::BootReport;
pub use choice::{ChoiceProgress, ChoiceStage, StartData};
pub use files::{Refusal, SaveFiles};
pub use format::StorageRules;
pub use frames::{FileSelectFrame, FlightFrame, FrameOfWork, SaveFrameEnd, SaveWork};
pub use menu::MenuReport;
pub use read::{EMPTY_FILE_AREA, EMPTY_FILE_STATION, FileSummary, ReadOutcome, ReadReceipt};
pub use route::{SavedStart, file_begins};
pub use state::{
    Cartridge, CheckValue, Completion, ContentFlags, DemoCount, Destination, Gear, MapContribution,
    MenuInspection, MoveDirection, NO_PLAY_TIME, PendingAction, PlayerProfile, Progress,
    RestartPoint, RetainedCheck, RetainedWords, RunSnapshot, SaveFilesState, SlotRecord, Stored,
    StoredArea, StoredRun, UnnamedParts, WorkingRun, blank_maps,
};
pub use write::{LiveRun, SaveCut, WriteStage};
