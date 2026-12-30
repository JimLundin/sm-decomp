#![cfg(not(doctest))]

pub mod block_program;
mod cells;
mod content;
mod door_cells;
mod drawing;
mod frame;
mod inputs;
mod motion;
mod places;
mod report;
mod rules;
mod screens;
mod state;

pub use crate::block_program::{
    Becomes, Blocks, Direction, Family, OwnStep, PatternCell, PatternLine, Reaction, Script,
};
pub use cells::{PlacedCell, RoomCells};
pub use content::{
    DoorExit, DoorExits, DoorLeads, DuplicateDoor, MissingShape, PackedSlope, PackedSlopes,
    RoomContent, SlopeRefusal, SlopeShape, SlopeShapes, SurfaceDepth,
};
pub use door_cells::{DoorContact, DoorRefusal, DoorStamp, LocatedDoorContact};
pub use drawing::{DrawLimits, Line, View};
pub use frame::{Frame, Refused};
pub use inputs::{HitBy, Meeting, Motion, Placement, Request, Run, ScreenChange};
pub use motion::{MotionRefusal, RoomWorld, SpanWay, admit_scroll_inside};
pub use places::{
    OtherDraw, OtherParts, PLACE_COUNT, Place, PlaceCountError, PlaceNumber, Places, Running,
    ScrollReaction, Touched,
};
pub use report::{Answer, Report};
pub use rules::{
    Bodies, Change, FirstStep, HitRule, List, MarkedNothing, Row, Rules, Start, Starter, TouchRule,
};
pub use screens::{SCREEN_COUNT, Screens, ScreensAtStart, ScreensSize};
pub use state::{ScrollRefusal, ScrollUnsupported, State};
