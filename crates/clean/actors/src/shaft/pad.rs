pub mod wait;

use core::num::Wrapping;

use serde::Deserialize;
use types::program::clip::{self, Clip};
use types::program::{At, Cursor, Frames, Program, Step, StepIndex};
use types::{Fixed, Pair, Parts, Px};

use crate::population::rules::Rules;
use crate::shaft::look::AlternatingLook;
use crate::shaft::pad::wait::PadWait;

const PAD_BELOW_HER: Px = Wrapping(28);
const COVER_Y: Px = Wrapping(97);
const ONE_PIXEL: Px = Wrapping(1);

const FIRST_ROW: StepIndex = StepIndex(0);
const SECOND_ROW: StepIndex = StepIndex(1);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PadProgram(
    #[serde(deserialize_with = "PadProgram::read_rows")] Program<Clip<AlternatingLook>>,
);

impl PadProgram {
    fn read_rows<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Program<Clip<AlternatingLook>>, D::Error> {
        let rows = Program::deserialize(deserializer)?;
        if let Some((Step::Goto(FIRST_ROW), shows @ [_, ..])) = rows.0.split_last()
            && shows.iter().all(|row| matches!(row, Step::Show { .. }))
        {
            Ok(rows)
        } else {
            Err(serde::de::Error::custom("invalid pad program"))
        }
    }

    #[must_use]
    pub fn new(
        first: (AlternatingLook, Frames),
        rest: impl IntoIterator<Item = (AlternatingLook, Frames)>,
    ) -> Self {
        let shows = core::iter::once(first)
            .chain(rest)
            .map(|(look, hold)| clip::show(look, hold));
        Self(Program(shows.chain([Step::Goto(FIRST_ROW)]).collect()))
    }

    #[must_use]
    pub const fn rows(&self) -> &Program<Clip<AlternatingLook>> {
        &self.0
    }

    #[must_use]
    pub fn admits(&self, cursor: Cursor) -> bool {
        clip::admits(cursor, &self.0)
    }

    #[must_use]
    pub fn legacy_cursor(&self, look: Option<AlternatingLook>) -> Option<Cursor> {
        let row = match look {
            None => return Some(clip::START),
            Some(AlternatingLook::First) => FIRST_ROW,
            Some(AlternatingLook::Second) => SECOND_ROW,
        };
        let cursor = Cursor {
            at: At::On(row),
            hold: Frames::ONE,
            counter: None,
        };
        if self.admits(cursor) {
            Some(cursor)
        } else {
            None
        }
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
        if let Some(wait) = self.wait.counted_down() {
            return PadRun {
                pad: Some(Self { wait, ..self }),
                her_y,
            };
        }
        if !above_floor(her_y, floor) {
            return PadRun {
                pad: None,
                her_y: floor,
            };
        }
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
    }

    fn advance_picture(mut self, program: &PadProgram) -> Self {
        self.cursor = clip::run(self.cursor, program.rows())
            .after
            .unwrap_or(clip::START);
        self
    }

    #[must_use]
    pub fn figure(self, program: &PadProgram) -> Option<PadFigure> {
        if !program.admits(self.cursor) {
            return None;
        }
        Some(PadFigure {
            look: *program.rows().showing(self.cursor)?,
            position: self.position,
        })
    }
}

const fn above_floor(her_y: Px, floor: Px) -> bool {
    her_y.0.wrapping_sub(floor.0).cast_signed() < 0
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
        if her_y == floor {
            return None;
        }
        Some(self)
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
        let mut her_y = her_height.pixel();
        let carried = self.pad.map(|pad| pad.run(her_y, rules.floor));
        if let Some(run) = &carried {
            her_y = run.her_y;
        }
        let pad_and_cover = Self {
            pad: carried
                .and_then(|run| run.pad)
                .map(|pad| pad.advance_picture(program)),
            cover: self.cover.and_then(|cover| cover.run(her_y, rules.floor)),
        };
        PadAndCoverStep {
            pad_and_cover,
            her_y: types::fixed(her_y, her_height.sub()),
            figures: PadAndCoverFigures {
                pad: pad_and_cover.pad.and_then(|pad| pad.figure(program)),
                cover: pad_and_cover.cover.map(|cover| cover.position),
            },
        }
    }

    #[must_use]
    pub fn admitted_by(&self, program: &PadProgram) -> bool {
        let Some(pad) = self.pad else {
            return true;
        };
        program.admits(pad.cursor)
    }

    #[must_use]
    pub const fn holds_her(&self) -> bool {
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
