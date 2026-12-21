use core::num::Wrapping;

use enum_map::Enum;
use serde::{Deserialize, Serialize};
use types::program::{self, At, Cursor, Event, Flow, Frames, NoRow, Program, Step, StepIndex};
use types::{Pair, Px};

const HOLD_LEFT: Px = Wrapping(16);
const HOLD_DOWN: Px = Wrapping(22);
const EVEN: u16 = 0;
const ODD: u16 = 1;
const FIDGET_SHOWS: usize = 8;
const GLOW_SHOWS: usize = 12;
const BABY_SHOWS: usize = FIDGET_SHOWS + GLOW_SHOWS;
const FIRST_FIDGET: BabyFigure = BabyFigure::Fidget(0);
const FIRST_GLOW: BabyFigure = BabyFigure::Glow(0);
const LAST_FIDGET: usize = FIDGET_SHOWS - 1;
const LAST_GLOW: usize = GLOW_SHOWS - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum BabyLook {
    First,
    Second,
    Third,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum BabyColours {
    Glow1,
    Glow2,
    Glow3,
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BabyFigure {
    Fidget(usize),
    Glow(usize),
}

impl BabyFigure {
    #[must_use]
    pub fn step(self, program: &BabyProgram) -> Option<StepIndex> {
        program
            .rows()
            .0
            .iter()
            .position(|row| matches!(row, Step::Show { shows, .. } if shows.figure == self))
            .map(StepIndex)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BabyShow {
    pub figure: BabyFigure,
    pub look: BabyLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BabySignal {
    Cry,
    Colours(BabyColours),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BabyChoice {
    pub odd: StepIndex,
    pub even: StepIndex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BabyFamily;

impl program::Family for BabyFamily {
    type Shows = BabyShow;
    type Hold = Frames;
    type Signal = BabySignal;
    type Spawn = NoRow;
    type Own = BabyChoice;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BabyProgram(#[serde(deserialize_with = "BabyProgram::read_rows")] Program<BabyFamily>);

impl BabyProgram {
    fn read_rows<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Program<BabyFamily>, D::Error> {
        Self::new(Program::deserialize(deserializer)?)
            .map(|program| program.0)
            .ok_or_else(|| serde::de::Error::custom("invalid baby program"))
    }

    #[must_use]
    pub fn new(rows: Program<BabyFamily>) -> Option<Self> {
        let program = Self(rows);
        if !valid_rows(program.rows()) || !program.follows(At::Before(StepIndex(0)), None) {
            return None;
        }
        let expected = (0..FIDGET_SHOWS)
            .map(BabyFigure::Fidget)
            .chain((0..GLOW_SHOWS).map(BabyFigure::Glow));
        if expected
            .into_iter()
            .all(|figure| program.admits_show(figure))
        {
            Some(program)
        } else {
            None
        }
    }

    fn admits_show(&self, figure: BabyFigure) -> bool {
        let Some(index) = figure.step(self) else {
            return false;
        };
        self.follows(At::On(index), Some(figure))
    }

    #[must_use]
    pub const fn rows(&self) -> &Program<BabyFamily> {
        &self.0
    }

    fn follows(&self, at: At, from: Option<BabyFigure>) -> bool {
        [EVEN, ODD].into_iter().all(|random| {
            let ran = self.play(entrance(at), random);
            let next = ran.after.and_then(|cursor| self.rows().showing(cursor));
            let (expected, arrival) = expected_entrance(from, random);
            matches!(next, Some(show) if show.figure == expected)
                && arrival.matches(signals(ran.handed))
        })
    }

    fn play(&self, cursor: Cursor, random: u16) -> program::Ran<'_, BabyFamily> {
        program::run(cursor, self.rows(), &mut BabyTurn { random })
    }
}

fn valid_rows(rows: &Program<BabyFamily>) -> bool {
    let allowed = rows.0.iter().all(|row| {
        matches!(
            row,
            Step::Show { .. } | Step::Family(_) | Step::Goto(_) | Step::Signal(_)
        )
    });
    let choices = rows
        .0
        .iter()
        .filter(|row| matches!(row, Step::Family(_)))
        .count();
    let shows = rows
        .0
        .iter()
        .filter(|row| matches!(row, Step::Show { .. }))
        .count();
    allowed && choices == 1 && shows == BABY_SHOWS
}

const fn expected_entrance(from: Option<BabyFigure>, random: u16) -> (BabyFigure, BabyArrival) {
    match from {
        Some(BabyFigure::Fidget(LAST_FIDGET)) if random == EVEN => (FIRST_GLOW, BabyArrival::Cry),
        None | Some(BabyFigure::Fidget(LAST_FIDGET)) => (FIRST_FIDGET, BabyArrival::Silent),
        Some(BabyFigure::Fidget(index)) => (
            BabyFigure::Fidget(index.saturating_add(1)),
            BabyArrival::Silent,
        ),
        Some(BabyFigure::Glow(LAST_GLOW)) => (FIRST_FIDGET, BabyArrival::Rest),
        Some(BabyFigure::Glow(index)) => {
            (BabyFigure::Glow(index.saturating_add(1)), BabyArrival::Glow)
        }
    }
}

enum BabyArrival {
    Silent,
    Cry,
    Glow,
    Rest,
}

impl BabyArrival {
    fn matches(self, mut signals: impl Iterator<Item = BabySignal>) -> bool {
        let first = signals.next();
        let valid = match self {
            Self::Silent => first.is_none(),
            Self::Cry => {
                first == Some(BabySignal::Cry)
                    && matches!(signals.next(), Some(BabySignal::Colours(_)))
            }
            Self::Glow => matches!(first, Some(BabySignal::Colours(_))),
            Self::Rest => first == Some(BabySignal::Colours(BabyColours::Rest)),
        };
        valid && signals.next().is_none()
    }
}

fn signals(events: Vec<Event<'_, BabyFamily>>) -> impl Iterator<Item = BabySignal> + use<'_> {
    events.into_iter().filter_map(|event| match event {
        Event::Signal(signal) => Some(*signal),
        Event::Show { .. } | Event::Spawn(_) => None,
    })
}

const fn entrance(at: At) -> Cursor {
    Cursor {
        at,
        hold: Frames::ONE,
        counter: None,
    }
}

struct BabyTurn {
    random: u16,
}

impl program::Owner<BabyFamily> for BabyTurn {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, choice: &BabyChoice) -> Flow {
        Flow::Goto(if self.random & ODD == ODD {
            choice.odd
        } else {
            choice.even
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baby {
    pub cursor: Option<Cursor>,
    pub position: Option<Pair<Px>>,
}

impl Baby {
    pub const NEW: Self = Self {
        cursor: None,
        position: None,
    };

    #[must_use]
    pub fn restore(self, program: &BabyProgram) -> Option<Self> {
        match self.cursor {
            Some(cursor) => Self::held_show(cursor, program).map(|_| self),
            None if self.position.is_none() => Some(self),
            None => None,
        }
    }

    #[must_use]
    pub fn from_legacy(
        figure: BabyFigure,
        runs: u16,
        position: Option<Pair<Px>>,
        program: &BabyProgram,
    ) -> Option<Self> {
        let step = figure.step(program)?;
        let Step::Show { hold, .. } = program.rows().0.get(step.0)? else {
            return None;
        };
        let remaining = hold.get().checked_sub(runs.checked_sub(1)?)?;
        Self {
            cursor: Some(Cursor {
                at: At::On(step),
                hold: Frames::new(remaining)?,
                counter: None,
            }),
            position,
        }
        .restore(program)
    }

    #[must_use]
    pub fn showing(self, program: &BabyProgram) -> Option<BabyShow> {
        Self::held_show(self.cursor?, program).map(|(show, _)| show)
    }

    #[must_use]
    pub fn runs_shown(self, program: &BabyProgram) -> Option<u16> {
        let cursor = self.cursor?;
        let (_, authored) = Self::held_show(cursor, program)?;
        authored
            .get()
            .checked_sub(cursor.hold.get())?
            .checked_add(1)
    }

    fn held_show(cursor: Cursor, program: &BabyProgram) -> Option<(BabyShow, Frames)> {
        let At::On(step) = cursor.at else {
            return None;
        };
        let Step::Show { shows, hold } = program.rows().0.get(step.0)? else {
            return None;
        };
        if cursor.counter.is_some() || cursor.hold > *hold {
            return None;
        }
        Some((*shows, *hold))
    }

    pub(super) fn run<'a>(
        &mut self,
        ridley: Pair<Px>,
        random: u16,
        program: &'a BabyProgram,
    ) -> impl Iterator<Item = BabySignal> + use<'a> {
        let cursor = self.cursor.unwrap_or(entrance(At::Before(StepIndex(0))));
        let ran = program.play(cursor, random);
        self.cursor = ran.after;
        self.position = Some(Pair {
            x: ridley.x - HOLD_LEFT,
            y: ridley.y + HOLD_DOWN,
        });
        signals(ran.handed)
    }
}
