//! What a frame reports (spec §1.4) beyond the state's screens.

use types::Cell;

use crate::cells::Answer;
use crate::drawing::Line;
use crate::reactions::SoundRequest;

/// The frame's outputs, each in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// `AnswersToHerMotion`: one per touch, in the order of the touches.
    pub answers: Vec<Answer>,
    /// `WhatTheScreenRedraws`: each cell a `Show` or a `Regrow` step wrote, in order, whether or
    /// not its look changed; the screen redraws them.
    pub written: Vec<Cell>,
    /// `ShownAtTheFramesEnd`: the lines the run drew, in the order drawn, the other parts' kept
    /// lines included at their places: each reaches the screen at the frame's end with its own
    /// looks. Where each lands in the screen's memory is the tile encoder's (E2).
    pub drawn: Vec<Line>,
    /// `Sounds`: the sounds the scripts asked for, each with its queue limit.
    pub sounds: Vec<SoundRequest>,
}
