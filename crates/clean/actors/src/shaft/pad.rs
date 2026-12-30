pub mod wait;

use core::num::Wrapping;

use types::program::clip::{self, Clip};
use types::program::{Cursor, Frames, Program, Step, StepIndex};
use types::{Fixed, Pair, Parts, Px, is_pixel_below};

use crate::population::rules::Rules;
use crate::refusal::ActorContentError;
use crate::shaft::look::AlternatingLook;
use crate::shaft::pad::wait::PadWait;

const PAD_BELOW_SAMUS: Px = Wrapping(28);
const COVER_Y: Px = Wrapping(97);
const ONE_PIXEL: Px = Wrapping(1);

const FIRST_ROW: StepIndex = StepIndex(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadFrame {
    pub look: AlternatingLook,
    pub hold: Frames,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "Program<Clip<AlternatingLook>>")]
pub struct PadProgram(Program<Clip<AlternatingLook>>);

impl TryFrom<Program<Clip<AlternatingLook>>> for PadProgram {
    type Error = ActorContentError;

    fn try_from(rows: Program<Clip<AlternatingLook>>) -> Result<Self, Self::Error> {
        if matches!(
            rows.steps().split_last(),
            Some((Step::Goto(FIRST_ROW), shows @ [_, ..]))
                if shows.iter().all(|row| matches!(row, Step::Show { .. }))
        ) {
            Ok(Self(rows))
        } else {
            Err(ActorContentError::PadProgram)
        }
    }
}

impl PadProgram {
    #[must_use]
    pub fn new(first: PadFrame, rest: Vec<PadFrame>) -> Self {
        let shows = core::iter::once(first)
            .chain(rest)
            .map(|frame| clip::show(frame.look, frame.hold));
        Self(Program(shows.chain([Step::Goto(FIRST_ROW)]).collect()))
    }

    #[must_use]
    pub const fn rows(&self) -> &Program<Clip<AlternatingLook>> {
        &self.0
    }

    #[must_use]
    pub fn can_admit(&self, cursor: Cursor) -> bool {
        clip::can_admit(cursor, &self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pad {
    pub wait: PadWait,
    pub position: Pair<Px>,
    pub cursor: Cursor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadFigure {
    pub look: AlternatingLook,
    pub position: Pair<Px>,
}

struct PadRun {
    pad: Option<Pad>,
    samus_y: Px,
}

impl Pad {
    fn place(samus: Pair<Px>, wait: PadWait) -> Self {
        Self {
            wait,
            position: Pair {
                x: samus.x,
                y: samus.y + PAD_BELOW_SAMUS,
            },
            cursor: clip::START,
        }
    }

    fn run(self, samus_y: Px, floor: Px) -> PadRun {
        match self.wait.counted_down() {
            Some(wait) => PadRun {
                pad: Some(Self { wait, ..self }),
                samus_y,
            },
            None => self.run_out(samus_y, floor),
        }
    }

    fn run_out(self, samus_y: Px, floor: Px) -> PadRun {
        if is_pixel_below(samus_y, floor) {
            PadRun {
                pad: Some(Self {
                    wait: PadWait::OVER,
                    position: Pair {
                        x: self.position.x,
                        y: samus_y + PAD_BELOW_SAMUS,
                    },
                    ..self
                }),
                samus_y: samus_y + ONE_PIXEL,
            }
        } else {
            PadRun {
                pad: None,
                samus_y: floor,
            }
        }
    }

    fn advance_picture(self, program: &PadProgram) -> Self {
        Self {
            cursor: clip::run(self.cursor, program.rows())
                .after
                .unwrap_or(clip::START),
            ..self
        }
    }

    #[must_use]
    pub fn figure(self, program: &PadProgram) -> Option<PadFigure> {
        if program.can_admit(self.cursor) {
            Some(PadFigure {
                look: program.rows().showing(self.cursor).copied()?,
                position: self.position,
            })
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cover {
    pub position: Pair<Px>,
}

impl Cover {
    const fn place(samus: Pair<Px>) -> Self {
        Self {
            position: Pair {
                x: samus.x,
                y: COVER_Y,
            },
        }
    }

    fn run(self, samus_y: Px, floor: Px) -> Option<Self> {
        if samus_y == floor { None } else { Some(self) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadAndCover {
    pub pad: Option<Pad>,
    pub cover: Option<Cover>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadCoverFigures {
    pub pad: Option<PadFigure>,
    pub cover: Option<Pair<Px>>,
}

impl PadCoverFigures {
    const NONE: Self = Self {
        pad: None,
        cover: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadCoverStep {
    pub pad_cover: PadAndCover,
    pub samus_y: Fixed,
    pub figures: PadCoverFigures,
}

impl PadAndCover {
    #[must_use]
    pub fn arrival(samus: Pair<Px>, rules: &Rules) -> PadCoverStep {
        PadCoverStep {
            pad_cover: Self {
                pad: Some(Pad::place(samus, rules.pad_wait)),
                cover: Some(Cover::place(samus)),
            },
            samus_y: types::px(samus.y),
            figures: PadCoverFigures::NONE,
        }
    }

    #[must_use]
    pub fn run(self, samus_height: Fixed, rules: &Rules, program: &PadProgram) -> PadCoverStep {
        let starting_y = samus_height.pixel();
        let PadRun {
            pad: carried_pad,
            samus_y,
        } = match self.pad {
            Some(pad) => pad.run(starting_y, rules.floor),
            None => PadRun {
                pad: None,
                samus_y: starting_y,
            },
        };
        let next_state = Self {
            pad: carried_pad.map(|pad| pad.advance_picture(program)),
            cover: self.cover.and_then(|cover| cover.run(samus_y, rules.floor)),
        };
        PadCoverStep {
            pad_cover: next_state,
            samus_y: types::fixed(samus_y, samus_height.sub()),
            figures: PadCoverFigures {
                pad: next_state.pad.and_then(|pad| pad.figure(program)),
                cover: next_state.cover.map(|cover| cover.position),
            },
        }
    }

    #[must_use]
    pub fn is_admitted_by(&self, program: &PadProgram) -> bool {
        self.pad
            .into_iter()
            .all(|pad| program.can_admit(pad.cursor))
    }

    #[must_use]
    pub const fn is_holding_samus(&self) -> bool {
        matches!(self.pad_hold(), types::PadHold::Holding)
    }

    #[must_use]
    pub const fn pad_hold(&self) -> types::PadHold {
        match &self.pad {
            Some(_) => types::PadHold::Holding,
            None => types::PadHold::Released,
        }
    }
}
