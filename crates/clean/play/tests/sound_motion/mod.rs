use core::num::Wrapping;

use player::State;
use player::movement::Phase;
use player::pose::{Action, Pose};
use types::weapons::FiringDirection;
use types::{Facing, Pair, Radius, WholeEnergy};

const RUNNER_FALL_FRACTION: u16 = 0x4000;
const SPINNER_FALL_FRACTION: u16 = 58_368;

pub fn falling_runner(energy: WholeEnergy) -> State {
    falling([40, 139], Action::Running, RUNNER_FALL_FRACTION, energy)
}

pub fn falling_spinner(energy: WholeEnergy) -> State {
    falling([40, 180], Action::Spinning, SPINNER_FALL_FRACTION, energy)
}

fn falling([x, y]: [u16; 2], action: Action, fall_fraction: u16, energy: WholeEnergy) -> State {
    let centre = Pair {
        x: types::fixed(Wrapping(x), u16::MAX),
        y: types::fixed(Wrapping(y), u16::MAX),
    };
    let mut state = State::appears(centre, Facing::Right, energy);
    state.figure.pose.action = action;
    state.movement.pose = state.figure.pose;
    state.movement.vertical.phase = Phase::Falling;
    state.movement.vertical.speed = types::fixed(Wrapping(3), fall_fraction);
    state
}

pub struct Floor {
    pub solid_from_row: Option<u16>,
}

impl player::HerPoses for Floor {
    fn radius(&self, pose: Pose) -> Option<Radius> {
        let height = if pose.action == Action::Spinning {
            12
        } else if pose.action == Action::Jumping {
            19
        } else {
            21
        };
        Some(Pair {
            x: Wrapping(5),
            y: Wrapping(height),
        })
    }

    fn cannon_heading(&self, _: Pose) -> Option<FiringDirection> {
        None
    }
}

impl Floor {
    const fn block(&self, row: u16) -> types::Block {
        match self.solid_from_row {
            Some(start) if row >= start => types::Block::Solid,
            _ => types::Block::Air,
        }
    }
}

impl types::World for Floor {
    type Reason = core::convert::Infallible;

    fn span(&self, span: types::Span) -> impl FnMut() -> Result<types::Block, Self::Reason> {
        let mut row = Wrapping(span.first.y());
        let row_step = Wrapping(u16::from(span.way == types::SpanWay::Down));
        move || {
            let block = self.block(row.0);
            row += row_step;
            Ok(block)
        }
    }

    fn lets_through(&self, _: types::Cell, _: types::Way) -> Result<bool, Self::Reason> {
        Ok(false)
    }

    fn solid_enemies(&self) -> &[types::Hitbox] {
        &[]
    }
}
