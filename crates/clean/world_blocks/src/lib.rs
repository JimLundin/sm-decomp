#![cfg(not(doctest))]
//! The blocks model, built from its behaviour spec alone: blocks that break and come back, the
//! scroll cells that change which screens the view may show, the stand-ins a room places, and what
//! her motion meets of each of the room's cells.
//!
//! The room's cells (`RoomCells`) hold the shared room cell (`types::room_cell::RoomCell`): its
//! kind, its mark and its look. A reacting cell's mark names one of the room's imported reactions
//! (`Reaction`, game content, in the room's `RoomContent`); the rules (`Rules`) say, by the
//! reaction's family, what her touches and the hits ask of its cell, and by the family a cell
//! marked `Nothing` is met as, what they ask of that. A started reaction takes one of 40 places
//! (`Places`), and each frame the run moves its script, a program of the shared kind
//! (`types::program`) of the blocks' family (`Blocks`), on by one frame (`TheScriptsRun`). A
//! step's show draws its
//! pattern's lines, and which of them reach the screen is the view's, the queue's and the
//! buffer's (`LinesInView`, `QueueLimits`, `DrawBuffer`).
//!
//! A caller holds the `State`. When a room starts it calls `State::start_room` with the room's
//! screens and placements; each frame it calls `State::step` with `Rules::default()` (or adjusted
//! rules), the room's content and the `Frame`: the requests in the frame's order (each cell met
//! as `Request::Meets`, with its `Meeting`: she inside it, her touch, or a hit), how she moves,
//! whether the run runs or is paused, the `View` the camera left and what the other parts queue
//! and draw (`OtherParts`), and reads the `Report`, the lines drawn included, and the state's
//! screens back. Her motion asks `RoomCells::meets` what she meets of each cell of a span of her
//! body (`WhatHerMotionMeets`).
//!
//! The `State` and the room's content save and load with serde, which they reach through
//! `types::serde`; a saved form loads only through its constructor's check, so a load never
//! admits a value the constructor would refuse. The 40 places and the 50 screens' kinds save as
//! lists, and a list of any other length fails to load.

mod cells;
mod content;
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
pub use content::{DoorLeads, RoomContent, SlopeShape, SlopeShapes, SurfaceDepth};
pub use drawing::{Direction, DrawLimits, Line, View};
pub use frame::{Frame, Refused};
pub use inputs::{Meeting, Placement, Request, Run, ScreenChange};
pub use motion::{BodySpan, CellMet, SpanStart, SpanWay};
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
