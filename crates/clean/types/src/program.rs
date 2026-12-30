pub mod clip;

use core::fmt::Debug;
use core::num;
use core::ops::ControlFlow;
use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::bounded::Bounded;
use crate::bounded::bounded_quantity;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoRow(core::convert::Infallible);

impl Serialize for NoRow {
    fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        match self.0 {}
    }
}

impl<'de> Deserialize<'de> for NoRow {
    fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Err(serde::de::Error::custom("this program has no such row"))
    }
}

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
    NextOpportunity,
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

impl Flow {
    const fn from(self, at: StepIndex) -> Went {
        match self {
            Self::Next => Went::To(at.next()),
            Self::NextOpportunity => Went::Holds(At::Before(at.next()), Frames::ONE),
            Self::Goto(to) => Went::To(to),
            Self::Hold(hold) => Went::Holds(At::On(at), hold),
            Self::Stay => Went::Holds(At::Before(at), Frames::ONE),
            Self::End => Went::Ends,
        }
    }
}

pub fn run<'p, F: Family>(
    cursor: Cursor,
    program: &'p Program<F>,
    owner: &mut impl Owner<F>,
) -> Ran<'p, F> {
    let Walked { after, handed } = Walk::run(cursor, |at, walk| {
        let Some(step) = program.step(at) else {
            return Went::Ends;
        };
        match step {
            Step::Show { shows, hold } => {
                walk.handed.push(Event::Show { step: at, shows });
                Went::Holds(At::On(at), owner.frames(hold))
            }
            &Step::Goto(to) => Went::To(to),
            &Step::Repeat { from, times } => walk.repeat(from, times, at),
            Step::Signal(signal) => {
                walk.handed.push(Event::Signal(signal));
                Went::To(at.next())
            }
            Step::Spawn(spawn) => {
                walk.handed.push(Event::Spawn(spawn));
                Went::To(at.next())
            }
            Step::Family(own) => owner.carry_out(own).from(at),
            Step::End => Went::Ends,
        }
    });
    Ran { after, handed }
}

#[must_use]
pub fn run_family<R>(
    cursor: Cursor,
    rows: &[R],
    mut carry_out: impl FnMut(StepIndex, &R) -> Flow,
) -> Option<Cursor> {
    Walk::<core::convert::Infallible>::run(cursor, |at @ StepIndex(index), _| {
        let Some(row) = rows.get(index) else {
            return Went::Ends;
        };
        carry_out(at, row).from(at)
    })
    .after
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Visit {
    step: StepIndex,
    counter: Option<Times>,
}

struct Walked<E> {
    after: Option<Cursor>,
    handed: Vec<E>,
}

struct Walk<E> {
    counter: Option<Times>,
    reached: BTreeSet<Visit>,
    handed: Vec<E>,
}

impl<E> Walk<E> {
    fn run(cursor: Cursor, mut take: impl FnMut(StepIndex, &mut Self) -> Went) -> Walked<E> {
        match cursor.hold.less_one() {
            Some(hold) => Walked {
                after: Some(Cursor { hold, ..cursor }),
                handed: Vec::new(),
            },
            None => Self::walk(cursor, &mut take),
        }
    }

    fn walk(cursor: Cursor, take: &mut impl FnMut(StepIndex, &mut Self) -> Went) -> Walked<E> {
        let start = match cursor.at {
            At::Before(step) => step,
            At::On(step) => step.next(),
        };
        let mut walk = Self {
            counter: cursor.counter,
            reached: BTreeSet::new(),
            handed: Vec::new(),
        };
        let after = match core::iter::repeat(()).try_fold(start, |at, ()| walk.step(at, take)) {
            ControlFlow::Break(after) => after,
            ControlFlow::Continue(_) => None,
        };
        Walked {
            after,
            handed: walk.handed,
        }
    }

    fn step(
        &mut self,
        at: StepIndex,
        take: &mut impl FnMut(StepIndex, &mut Self) -> Went,
    ) -> ControlFlow<Option<Cursor>, StepIndex> {
        let first = self.reached.insert(Visit {
            step: at,
            counter: self.counter,
        });
        if first {
            match take(at, self) {
                Went::To(next) => ControlFlow::Continue(next),
                Went::Holds(stands, hold) => ControlFlow::Break(Some(self.standing(stands, hold))),
                Went::Ends => ControlFlow::Break(None),
            }
        } else {
            ControlFlow::Break(None)
        }
    }

    const fn standing(&self, at: At, hold: Frames) -> Cursor {
        Cursor {
            at,
            hold,
            counter: self.counter,
        }
    }

    fn repeat(&mut self, from: StepIndex, times: Times, at: StepIndex) -> Went {
        self.counter = self.counter.unwrap_or(times).less_one();
        match self.counter {
            Some(_) => Went::To(from),
            None => Went::To(at.next()),
        }
    }
}

impl<F: Family> Program<F> {
    #[must_use]
    pub fn step(&self, StepIndex(index): StepIndex) -> Option<&Step<F>> {
        self.0.get(index)
    }

    #[must_use]
    pub const fn steps(&self) -> &[Step<F>] {
        self.0.as_slice()
    }

    pub fn shown(&self) -> impl Iterator<Item = &F::Shows> {
        self.0.iter().filter_map(|step| match step {
            Step::Show { shows, .. } => Some(shows),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        })
    }

    #[must_use]
    pub fn showing(&self, cursor: Cursor) -> Option<&F::Shows> {
        let At::On(step) = cursor.at else {
            return None;
        };
        match self.step(step)? {
            Step::Show { shows, .. } => Some(shows),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        }
    }

    pub fn step_mut(&mut self, StepIndex(index): StepIndex) -> Option<&mut Step<F>> {
        self.0.get_mut(index)
    }

    pub fn replace_step(&mut self, StepIndex(index): StepIndex, step: Step<F>) -> Option<Step<F>> {
        self.0
            .get_mut(index)
            .map(|slot| core::mem::replace(slot, step))
    }

    pub const fn steps_mut(&mut self) -> &mut [Step<F>] {
        self.0.as_mut_slice()
    }
}

#[cfg(test)]
mod tests;
