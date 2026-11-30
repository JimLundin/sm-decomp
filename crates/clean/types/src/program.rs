//! Programs: the lists of timed steps every scripted thing of the game runs, and their one runner
//! (blocks' spec §2 and `TheScriptsRun`, with "The shared steps' cases").
//!
//! A program is its steps in order, numbered from 0 (`Program`, `Step`, `StepIndex`). It belongs
//! to a family (`program::Family`), which names what its shows show, how its holds are given,
//! what its signals hand over, what its spawns ask for and which steps of its own it has. The
//! part that runs a program is its owner (`Owner`): it turns a show's hold into frames and
//! carries out the family's own steps, answering where the program goes (`Flow`). Where a
//! running program stands is its `Cursor`, which its owner holds and saves. Each frame `run`
//! moves a cursor on by one frame and hands back what the program handed out on the way
//! (`program::Event`), borrowed from the program, for the owner to act on in that order.
//!
//! Of a program, a pack (which a player may load in place of the game's looks and sounds) may
//! replace a show's payload, what the show shows (`Family::Shows`), and nothing else: never its
//! steps, its holds, its signals or the family's own steps.
//!
//! The names `Family` and `Event` are also names elsewhere in the shared types (`types::Family`,
//! `types::Event`), as is `Hold` (`types::intro::Hold`): from outside this module they are always
//! written module-qualified, `program::Family`, `program::Event`, `Flow::Hold`, `Family::Hold`.

use core::fmt::Debug;
use core::num;
use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Frames of a hold, 1 to 65,535: no hold of 0 exists, so no frame ends with one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Frames(num::NonZeroU16);

impl Frames {
    /// One frame, as a cursor that stays before a step holds (`Flow::Stay`).
    pub const ONE: Self = Self(num::NonZeroU16::MIN);

    /// This many frames, if there are 1 to 65,535.
    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        match num::NonZeroU16::new(frames) {
            Some(frames) => Some(Self(frames)),
            None => None,
        }
    }

    /// How many frames.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0.get()
    }

    /// One frame fewer, or none when this was the last.
    const fn less_one(self) -> Option<Self> {
        Self::new(self.get().saturating_sub(1))
    }
}

/// How many times a repeat plays its stretch in all, or how many are left: 1 to 65,535.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Times(num::NonZeroU16);

impl Times {
    /// This many times, if there are 1 to 65,535.
    #[must_use]
    pub const fn new(times: u16) -> Option<Self> {
        match num::NonZeroU16::new(times) {
            Some(times) => Some(Self(times)),
            None => None,
        }
    }

    /// How many times.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0.get()
    }

    /// One time fewer, or none when this was the last.
    const fn less_one(self) -> Option<Self> {
        Self::new(self.get().saturating_sub(1))
    }
}

/// A step's number in its program, from 0. A number past the program's last names no step: a
/// walk that reaches it ends the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StepIndex(pub usize);

impl StepIndex {
    /// The step after this one.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

/// A family of programs: the types of its steps' rows, and nothing it does.
///
/// What it shows, how its holds are given, what it signals and spawns and what its own steps
/// are, so that a family's rows can be shared types while what they do is its owner's. Each row
/// is plain content: it compares, prints, and saves and loads with the program that holds it.
pub trait Family {
    /// What a show shows: its payload, the one part of a program a pack may replace.
    type Shows: Row;
    /// How a show's hold is given; its owner turns it into frames (`Owner::frames`).
    type Hold: Row;
    /// What a signal hands over to the owner.
    type Signal: Row;
    /// What a spawn asks the owner to start.
    type Spawn: Row;
    /// The family's own steps, which its owner carries out (`Owner::carry_out`).
    type Own: Row;
}

/// A row of a program's step: plain content, which compares, prints, and saves and loads.
pub trait Row: Clone + Debug + Eq + Serialize + DeserializeOwned {}

impl<T: Clone + Debug + Eq + Serialize + DeserializeOwned> Row for T {}

/// One step of a program (`TheScriptsRun`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound = "")]
pub enum Step<F: Family> {
    /// What it shows begins, and the program holds on it for its hold, as its owner turns it
    /// into frames.
    Show {
        /// What it shows.
        shows: F::Shows,
        /// How long it holds, as the family gives it.
        hold: F::Hold,
    },
    /// Go on from this step, in the same frame.
    Goto(StepIndex),
    /// Play the stretch from step `from` to this one `times` times in all, keeping one count of
    /// the times left, then go on past it, in the same frame.
    Repeat {
        /// The stretch's first step.
        from: StepIndex,
        /// How many times it plays in all.
        times: Times,
    },
    /// Hand this to the owner, and go on to the next step in the same frame.
    Signal(F::Signal),
    /// Ask the owner to start this, and go on to the next step in the same frame.
    Spawn(F::Spawn),
    /// The family's own step: its owner carries it out and answers where the program goes.
    Family(F::Own),
    /// The program ends.
    End,
}

/// A program: its steps in order, numbered by `StepIndex` from 0.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound = "")]
pub struct Program<F: Family>(pub Vec<Step<F>>);

/// Where in its program a cursor stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum At {
    /// Before this step: the next walk starts at it.
    Before(StepIndex),
    /// On this step, which holds: the next walk starts after it.
    On(StepIndex),
}

/// Where a running program stands.
///
/// Before a step or on the step that holds, the frames it still holds, and the count left of a
/// repeat it is in, or none. Its owner holds it, saves it and may set it at any value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    /// Where it stands.
    pub at: At,
    /// The frames it still holds there.
    pub hold: Frames,
    /// The count left of the repeat it is in, or none.
    pub counter: Option<Times>,
}

/// Where a program goes after its family's own step, as its owner answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// On to the next step, at once.
    Next,
    /// On from this step, at once.
    Goto(StepIndex),
    /// Stand on the step, holding these frames as they are.
    Hold(Frames),
    /// Wait before the step for this frame, and try it again in the next.
    Stay,
    /// The program ends.
    End,
}

/// The owner of a running program: the part that runs it, which answers for its family.
pub trait Owner<F: Family> {
    /// The frames a show's hold lasts.
    fn frames(&self, hold: &F::Hold) -> Frames;

    /// Carries out the family's own step `own` once, and answers where the program goes.
    fn carry_out(&mut self, own: &F::Own) -> Flow;
}

/// What a program handed out as it ran, borrowed from the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event<'p, F: Family> {
    /// The show at `step` began, showing `shows`.
    Show {
        /// The show's step.
        step: StepIndex,
        /// What it shows.
        shows: &'p F::Shows,
    },
    /// A signal handed this over.
    Signal(&'p F::Signal),
    /// A spawn asked for this to start.
    Spawn(&'p F::Spawn),
}

/// One frame of a program: the cursor after it, or none once the program ended, and what it
/// handed out, in the order handed.
#[derive(Debug, PartialEq, Eq)]
pub struct Ran<'p, F: Family> {
    /// Where the program stands after the frame; none once it ended.
    pub after: Option<Cursor>,
    /// What it handed out, in order.
    pub handed: Vec<Event<'p, F>>,
}

/// Where one step of a walk leads.
enum Went {
    /// On to this step, in the same frame.
    To(StepIndex),
    /// The walk stops here, holding these frames.
    Holds(At, Frames),
    /// The program ends.
    Ends,
}

/// A walk through a program's steps in one frame: the count of the repeat it is in, what it has
/// handed out, and where it has been with which count.
struct Walk<'p, F: Family> {
    /// The program walked.
    program: &'p Program<F>,
    /// The count left of the repeat it is in, or none.
    counter: Option<Times>,
    /// What it has handed out, in order.
    handed: Vec<Event<'p, F>>,
    /// Each step it has reached, with the count it had there.
    reached: BTreeSet<(StepIndex, Option<Times>)>,
}

/// `TheScriptsRun`: one frame of `program`, standing at `cursor`, with `owner` answering for its
/// family.
///
/// A hold over 1 counts down by one frame, and the program stands where it stood with
/// its count. A hold of 1 runs out, and the program walks on from the step after the one it is
/// on, or from the step it stands before, through the steps that take no time, until a step that
/// holds or its end.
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
    /// Walks from step `at` until a step holds or the program ends. A step past the program's
    /// last ends it, and so does a walk that comes back to a step with the count it had there
    /// before, which goes round for ever without reaching a step that holds.
    fn from(mut self, mut at: StepIndex, owner: &mut impl Owner<F>) -> Ran<'p, F> {
        let after = loop {
            let program = self.program;
            let first_time = self.reached.insert((at, self.counter));
            let step = program.0.get(at.0).filter(|_| first_time);
            match step.map_or(Went::Ends, |step| self.take(step, at, owner)) {
                Went::To(next) => at = next,
                Went::Holds(stands, hold) => {
                    break Some(Cursor {
                        at: stands,
                        hold,
                        counter: self.counter,
                    });
                }
                Went::Ends => break None,
            }
        };
        Ran {
            after,
            handed: self.handed,
        }
    }

    /// Takes `step`, step `at` of the program: where it leads.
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

    /// The repeat at step `at`, of the stretch from step `from`, `times` times in all: with a
    /// count left (`times` if none yet) over 1, one time fewer and on from `from`; at 1, the
    /// count none and on past the repeat.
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
    /// What the program shows where `cursor` stands: the show it stands on; nothing when it
    /// stands before a step, or on a step that isn't a show.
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
