#![cfg(not(doctest))]

mod cells;
mod content;
mod door_cells;
mod drawing;
mod frame;
mod inputs;
mod motion;
mod places;
mod reactions;
mod report;
mod rules;
mod screens;
mod state;

pub use cells::RoomCells;
pub use content::{
    DoorLeads, MissingShape, PlacedDoor, RoomContent, SlopeShape, SlopeShapes, SurfaceDepth,
};
pub use door_cells::{DoorContact, DoorRefusal};
pub use drawing::{Direction, DrawLimits, Line, View};
pub use frame::{Frame, Refused};
pub use inputs::{Meeting, Placement, Request, Run, ScreenChange};
pub use motion::{BodySpan, CellMet, MotionRefusal, RoomWorld, SpanStart, SpanWay};
pub use places::{
    OtherDraw, OtherParts, PLACE_COUNT, Place, PlaceNumber, Places, Running, ScrollReaction,
    Touched,
};
pub use reactions::{
    Becomes, Blocks, NoSpawn, OwnStep, PatternCell, PatternLine, Reaction, SoundRequest,
};
pub use report::{Answer, Report};
pub use rules::{
    Bodies, Change, FirstStep, HitRule, HoldUntilRun, List, Row, Rules, Start, Starter, TouchRule,
};
pub use screens::{SCREEN_COUNT, Screens, ScreensAtStart, ScreensSize};
pub use state::State;
