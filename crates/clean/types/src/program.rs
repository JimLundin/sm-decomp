use core::fmt::Debug;
use core::num;
use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::bounded::Bounded;

const LONGEST_HOLD: u16 = 65_535;
const MOST_TIMES: u16 = 65_535;

bounded_quantity! {
    pub struct Frames(Bounded<num::NonZeroU16, 1, LONGEST_HOLD>) as u16;
}

impl Frames {
    pub const ONE: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn of<const FRAMES: u16>() -> Self {
        Self(Bounded::constant::<FRAMES>())
    }

    #[must_use]
    pub const fn less_one(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

bounded_quantity! {
    pub struct Times(Bounded<num::NonZeroU16, 1, MOST_TIMES>) as u16;
}

impl Times {
    const fn less_one(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StepIndex(pub usize);

impl StepIndex {
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

pub trait Family {
    type Shows: Row;
    type Hold: Row;
    type Signal: Row;
    type Spawn: Row;
    type Own: Row;
}

pub trait Row: Clone + Debug + Eq + Serialize + DeserializeOwned {}

impl<T: Clone + Debug + Eq + Serialize + DeserializeOwned> Row for T {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoRow {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound = "")]
pub enum Step<F: Family> {
    Show { shows: F::Shows, hold: F::Hold },
    Goto(StepIndex),
    Repeat { from: StepIndex, times: Times },
    Signal(F::Signal),
    Spawn(F::Spawn),
    Family(F::Own),
    End,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound = "")]
pub struct Program<F: Family>(pub Vec<Step<F>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum At {
    Before(StepIndex),
    On(StepIndex),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub at: At,
    pub hold: Frames,
    pub counter: Option<Times>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    Next,
    Goto(StepIndex),
    Hold(Frames),
    Stay,
    End,
}

pub trait Owner<F: Family> {
    fn frames(&self, hold: &F::Hold) -> Frames;

    fn carry_out(&mut self, own: &F::Own) -> Flow;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event<'p, F: Family> {
    Show {
        step: StepIndex,
        shows: &'p F::Shows,
    },
    Signal(&'p F::Signal),
    Spawn(&'p F::Spawn),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Ran<'p, F: Family> {
    pub after: Option<Cursor>,
    pub handed: Vec<Event<'p, F>>,
}

enum Went {
    To(StepIndex),
    Holds(At, Frames),
    Ends,
}

struct Walk<'p, F: Family> {
    program: &'p Program<F>,
    counter: Option<Times>,
    handed: Vec<Event<'p, F>>,
    reached: BTreeSet<(StepIndex, Option<Times>)>,
}

pub fn run<'p, F: Family>(
    cursor: Cursor,
    program: &'p Program<F>,
    owner: &mut impl Owner<F>,
) -> Ran<'p, F> {
    if let Some(hold) = cursor.hold.less_one() {
        return Ran {
            after: Some(Cursor { hold, ..cursor }),
            handed: Vec::new(),
        };
    }
    let from = match cursor.at {
        At::Before(step) => step,
        At::On(step) => step.next(),
    };
    let walk = Walk {
        program,
        counter: cursor.counter,
        handed: Vec::new(),
        reached: BTreeSet::new(),
    };
    walk.from(from, owner)
}

impl<'p, F: Family> Walk<'p, F> {
    fn from(mut self, mut at: StepIndex, owner: &mut impl Owner<F>) -> Ran<'p, F> {
        while let Some(step) = self.visit(at) {
            match self.take(step, at, owner) {
                Went::To(next) => at = next,
                Went::Holds(stands, hold) => return self.holds(stands, hold),
                Went::Ends => break,
            }
        }
        self.ended(None)
    }

    /// Records the step and counter pair, and gives the step only when the program has one there
    /// and the walk has not reached that pair before.
    fn visit(&mut self, at: StepIndex) -> Option<&'p Step<F>> {
        let first_time = self.reached.insert((at, self.counter));
        self.program.0.get(at.0).filter(|_| first_time)
    }

    fn holds(self, stands: At, hold: Frames) -> Ran<'p, F> {
        let counter = self.counter;
        self.ended(Some(Cursor {
            at: stands,
            hold,
            counter,
        }))
    }

    fn ended(self, after: Option<Cursor>) -> Ran<'p, F> {
        Ran {
            after,
            handed: self.handed,
        }
    }

    fn take(&mut self, step: &'p Step<F>, at: StepIndex, owner: &mut impl Owner<F>) -> Went {
        match step {
            Step::Show { shows, hold } => {
                self.handed.push(Event::Show { step: at, shows });
                Went::Holds(At::On(at), owner.frames(hold))
            }
            Step::Goto(to) => Went::To(*to),
            Step::Repeat { from, times } => self.repeat(*from, *times, at),
            Step::Signal(signal) => {
                self.handed.push(Event::Signal(signal));
                Went::To(at.next())
            }
            Step::Spawn(spawn) => {
                self.handed.push(Event::Spawn(spawn));
                Went::To(at.next())
            }
            Step::Family(own) => match owner.carry_out(own) {
                Flow::Next => Went::To(at.next()),
                Flow::Goto(to) => Went::To(to),
                Flow::Hold(hold) => Went::Holds(At::On(at), hold),
                Flow::Stay => Went::Holds(At::Before(at), Frames::ONE),
                Flow::End => Went::Ends,
            },
            Step::End => Went::Ends,
        }
    }

    fn repeat(&mut self, from: StepIndex, times: Times, at: StepIndex) -> Went {
        self.counter = self.counter.unwrap_or(times).less_one();
        if self.counter.is_some() {
            Went::To(from)
        } else {
            Went::To(at.next())
        }
    }
}

impl<F: Family> Program<F> {
    #[must_use]
    pub fn showing(&self, cursor: Cursor) -> Option<&F::Shows> {
        let At::On(step) = cursor.at else {
            return None;
        };
        match self.0.get(step.0)? {
            Step::Show { shows, .. } => Some(shows),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        }
    }
}

#[cfg(test)]
mod tests;
