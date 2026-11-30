use types::block_program::SoundRequest;
use types::room_cell::ReactingBody;
use types::{Block, Cell};

use crate::drawing::Line;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub answers: Vec<Answer>,
    pub written: Vec<Cell>,
    pub drawn: Vec<Line>,
    pub sounds: Vec<SoundRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Air,
    Solid,
    Other,
}

impl Answer {
    #[must_use]
    pub const fn by_body(body: ReactingBody) -> Self {
        match body {
            ReactingBody::Block => Self::Solid,
            ReactingBody::Air => Self::Air,
        }
    }

    #[must_use]
    pub const fn by_motion(met: Block) -> Self {
        match met {
            Block::Air | Block::StandsFor(_) => Self::Air,
            Block::Solid | Block::Answered | Block::Slope(_) | Block::Stepped(_) => Self::Solid,
        }
    }
}
