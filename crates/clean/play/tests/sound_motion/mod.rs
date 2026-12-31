use core::num::Wrapping;
use std::collections::BTreeMap;
use std::iter::{RepeatN, repeat_n};

use player::State;
use player::appearance::{Animation, Appearance, Figure};
use player::movement::{Dashing, Phase, Run, Samus, Vertical};
use player::pose::{Action, Pose};
use tilemap::{DoorExits, RoomCells, RoomContent, RoomWorld};
use types::room_cell::{CellKind, Mark, RoomCell};
use types::weapons::FiringDirection;
use types::{Facing, Look, Pair, Picture, Radius, WholeEnergy};

const RUNNER_FALL_FRACTION: u16 = 0x4000;
const SPINNER_FALL_FRACTION: u16 = 58_368;

pub(crate) fn falling_runner(energy: WholeEnergy) -> State {
    falling([40, 139], Action::Running, RUNNER_FALL_FRACTION, energy)
}

pub(crate) fn falling_spinner(energy: WholeEnergy) -> State {
    falling([40, 180], Action::Spinning, SPINNER_FALL_FRACTION, energy)
}

pub(crate) fn with_boost(state: &State, animation: Animation) -> State {
    let movement = state.movement;
    let run = movement.run;
    let appearance = state.appearance;
    State {
        movement: Samus {
            run: Run {
                dashing: Dashing::On,
                ..run
            },
            ..movement
        },
        appearance: Appearance {
            animation,
            ..appearance
        },
        last_draw_jump: state.last_draw_jump,
        drawn_controls: state.drawn_controls,
        travelled: state.travelled,
        figure: state.figure,
    }
}

fn falling([x, y]: [u16; 2], action: Action, fall_fraction: u16, energy: WholeEnergy) -> State {
    let centre = Pair {
        x: types::fixed(Wrapping(x), u16::MAX),
        y: types::fixed(Wrapping(y), u16::MAX),
    };
    let state = State::appears(centre, Facing::Right, energy);
    let movement = state.movement;
    let figure = state.figure;
    let resting = figure.pose;
    let vertical = movement.vertical;
    let pose = Pose { action, ..resting };
    State {
        figure: Figure {
            pose,
            sprite: figure.sprite,
        },
        movement: Samus {
            pose,
            vertical: Vertical {
                phase: Phase::Falling,
                speed: types::fixed(Wrapping(3), fall_fraction),
                ..vertical
            },
            ..movement
        },
        ..state
    }
}

pub(crate) struct Floor {
    cells: RoomCells,
    content: RoomContent,
}

const COLUMNS: u8 = 16;
const ROWS: u16 = 260;
fn floor_row(row: u16, solid_from_row: Option<u16>) -> RepeatN<RoomCell> {
    let cell = RoomCell {
        kind: floor_kind(row, solid_from_row),
        mark: Mark::Number(0),
        look: Look::unflipped(Picture::new(0).unwrap()),
    };
    repeat_n(cell, usize::from(COLUMNS))
}

impl Floor {
    pub(crate) fn new(solid_from_row: Option<u16>) -> Self {
        let cells = (0..ROWS).flat_map(|row| floor_row(row, solid_from_row));
        Self {
            cells: RoomCells::new(COLUMNS, cells.collect()).unwrap(),
            content: RoomContent {
                reactions: BTreeMap::new(),
                doors: DoorExits::empty(),
            },
        }
    }

    pub(crate) const fn world(&self) -> RoomWorld<'_> {
        RoomWorld {
            cells: &self.cells,
            content: &self.content,
            enemies: &[],
        }
    }
}

const fn floor_kind(row: u16, solid_from_row: Option<u16>) -> CellKind {
    match solid_from_row {
        Some(start) => {
            if row >= start {
                CellKind::Solid
            } else {
                CellKind::Air
            }
        }
        None => CellKind::Air,
    }
}

impl player::SamusPoses for Floor {
    fn radius(&self, pose: Pose) -> Option<Radius> {
        let height = match pose.action {
            Action::Spinning => 12,
            Action::Jumping => 19,
            Action::AgainstWall
            | Action::Crouching
            | Action::Falling
            | Action::Landing(_)
            | Action::Leaping
            | Action::Moonwalking
            | Action::Morphing
            | Action::Recoiling
            | Action::Rolling
            | Action::Running
            | Action::StandingUp
            | Action::Still
            | Action::TakingOff
            | Action::Turning(_)
            | Action::Unmorphing
            | Action::WallJumping => 21,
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
