pub mod wait;

use core::num::Wrapping;

use serde::Deserialize;
use types::program::clip::{self, Clip};
use types::program::{Cursor, Frames, Program, Step, StepIndex};
use types::{Fixed, Pair, Parts, Px, is_pixel_below};

use crate::population::rules::Rules;
use crate::shaft::look::AlternatingLook;
use crate::shaft::pad::wait::PadWait;

const PAD_BELOW_HER: Px = Wrapping(28);
const COVER_Y: Px = Wrapping(97);
const ONE_PIXEL: Px = Wrapping(1);

const FIRST_ROW: StepIndex = StepIndex(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadFrame {
    pub look: AlternatingLook,
    pub hold: Frames,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PadProgram(
    #[serde(deserialize_with = "PadProgram::read_rows")] Program<Clip<AlternatingLook>>,
);

impl PadProgram {
    fn read_rows<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Program<Clip<AlternatingLook>>, D::Error> {
        let rows = Program::deserialize(deserializer)?;
        if matches!(
            rows.steps().split_last(),
            Some((Step::Goto(FIRST_ROW), shows @ [_, ..]))
                if shows.iter().all(|row| matches!(row, Step::Show { .. }))
        ) {
            Ok(rows)
        } else {
            Err(serde::de::Error::custom("invalid pad program"))
        }
    }

    #[must_use]
    pub fn new(first: PadFrame, rest: impl IntoIterator<Item = PadFrame>) -> Self {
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
        clip::admits(cursor, &self.0)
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
    her_y: Px,
}

impl Pad {
    fn place(her: Pair<Px>, wait: PadWait) -> Self {
        Self {
            wait,
            position: Pair {
                x: her.x,
                y: her.y + PAD_BELOW_HER,
            },
            cursor: clip::START,
        }
    }

    fn run(self, her_y: Px, floor: Px) -> PadRun {
        match self.wait.counted_down() {
            Some(wait) => PadRun {
                pad: Some(Self { wait, ..self }),
                her_y,
            },
            None => self.settle(her_y, floor),
        }
    }

    fn settle(self, her_y: Px, floor: Px) -> PadRun {
        if is_pixel_below(her_y, floor) {
            PadRun {
                pad: Some(Self {
                    wait: PadWait::OVER,
                    position: Pair {
                        x: self.position.x,
                        y: her_y + PAD_BELOW_HER,
                    },
                    ..self
                }),
                her_y: her_y + ONE_PIXEL,
            }
        } else {
            PadRun {
                pad: None,
                her_y: floor,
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
    const fn place(her: Pair<Px>) -> Self {
        Self {
            position: Pair {
                x: her.x,
                y: COVER_Y,
            },
        }
    }

    fn run(self, her_y: Px, floor: Px) -> Option<Self> {
        if her_y == floor { None } else { Some(self) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadAndCover {
    pub pad: Option<Pad>,
    pub cover: Option<Cover>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadAndCoverFigures {
    pub pad: Option<PadFigure>,
    pub cover: Option<Pair<Px>>,
}

impl PadAndCoverFigures {
    const NONE: Self = Self {
        pad: None,
        cover: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadAndCoverStep {
    pub pad_and_cover: PadAndCover,
    pub her_y: Fixed,
    pub figures: PadAndCoverFigures,
}

impl PadAndCover {
    #[must_use]
    pub fn arrival(her: Pair<Px>, rules: &Rules) -> PadAndCoverStep {
        PadAndCoverStep {
            pad_and_cover: Self {
                pad: Some(Pad::place(her, rules.pad_wait)),
                cover: Some(Cover::place(her)),
            },
            her_y: types::px(her.y),
            figures: PadAndCoverFigures::NONE,
        }
    }

    #[must_use]
    pub fn run(self, her_height: Fixed, rules: &Rules, program: &PadProgram) -> PadAndCoverStep {
        let starting_y = her_height.pixel();
        let PadRun {
            pad: carried_pad,
            her_y,
        } = match self.pad {
            Some(pad) => pad.run(starting_y, rules.floor),
            None => PadRun {
                pad: None,
                her_y: starting_y,
            },
        };
        let next_state = Self {
            pad: carried_pad.map(|pad| pad.advance_picture(program)),
            cover: self.cover.and_then(|cover| cover.run(her_y, rules.floor)),
        };
        PadAndCoverStep {
            pad_and_cover: next_state,
            her_y: types::fixed(her_y, her_height.sub()),
            figures: PadAndCoverFigures {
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
    pub const fn is_holding_her(&self) -> bool {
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
