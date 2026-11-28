//! What a frame reports (spec §1.4) beyond the state's screens.

use types::room_cell::ReactingBody;
use types::{Block, Cell};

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

/// How a touch of a cell meets her motion (spec §1.4, `AnswersToHerMotion`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// She passes it.
    Air,
    /// It stops her.
    Solid,
    /// A cell marked `Other`: its part answers it.
    Other,
}

impl Answer {
    /// `AnswersToHerMotion`: a touch that asks nothing of a reacting cell meets it by its body:
    /// a block stops her, reacting air lets her through.
    #[must_use]
    pub const fn by_body(body: ReactingBody) -> Self {
        match body {
            ReactingBody::Block => Self::Solid,
            ReactingBody::Air => Self::Air,
        }
    }

    /// `AnswersToHerMotion`: a touch of a cell that doesn't react meets it as her motion does
    /// (`WhatHerMotionMeets`): air, and a stand-in, which a touch names only once resolved to the
    /// end of its chain, let her through; every other cell stops her.
    #[must_use]
    pub const fn by_motion(met: Block) -> Self {
        match met {
            Block::Air | Block::StandsFor(_) => Self::Air,
            Block::Solid | Block::Answered | Block::Slope(_) | Block::Stepped(_) => Self::Solid,
        }
    }
}
