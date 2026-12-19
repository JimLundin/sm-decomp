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
pub use format::SaveFormat;
pub use frames::{FileSelectFrame, FlightFrame, FrameOfWork, SaveFrameEnd, SaveWork};
pub use menu::MenuReport;
pub use read::{
    EMPTY_FILE_AREA, EMPTY_FILE_STATION, FileSummary, ReadOutcome, ReadReceipt, integrity_pair,
};
pub use route::{SavedStart, file_begins};
pub use selection::{initial_cursor, selection_of, slot_number};
pub use state::{
    BatteryImage, Cartridge, CheckPair, CompletionMark, ContentFlags, DemoCount, Destination,
    DirectionBindings, EncodedRun, Gear, IMAGE_BYTES, MARK_BYTES, MenuInspection, MoveDirection,
    NO_PLAY_TIME, PAYLOAD_WORDS, PendingAction, PlayerProfile, Progress, RETAINED_BYTES,
    RememberedMaps, RememberedSelection, RestartPoint, RetainedBytes, RetainedCartridgeData,
    RetainedWords, RunSnapshot, SPARE_WORDS, SaveFilesState, SlotRecord, Stored, StoredArea,
    UnnamedParts, WorkingRun, blank_maps,
};
pub use write::{LiveRun, SaveCut, WriteStage};
