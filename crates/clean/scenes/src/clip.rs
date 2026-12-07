use core::marker::PhantomData;

use types::program::{self, At, Cursor, Flow, Frames, NoRow, Program, Ran, Step, StepIndex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip<T>(PhantomData<T>);

impl<T: program::Row> program::Family for Clip<T> {
    type Shows = T;
    type Hold = Frames;
    type Signal = NoRow;
    type Spawn = NoRow;
    type Own = NoRow;
}

pub const START: Cursor = Cursor {
    at: At::Before(StepIndex(0)),
    hold: Frames::ONE,
    counter: None,
};

struct Holds;

impl<T: program::Row> program::Owner<Clip<T>> for Holds {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, _own: &NoRow) -> Flow {
        Flow::End
    }
}

#[must_use]
pub const fn show<T: program::Row>(shows: T, hold: Frames) -> Step<Clip<T>> {
    Step::Show { shows, hold }
}

pub fn run<T: program::Row>(cursor: Cursor, clip: &Program<Clip<T>>) -> Ran<'_, Clip<T>> {
    program::run(cursor, clip, &mut Holds)
}

#[must_use]
pub fn advanced<T: program::Row>(cursor: Cursor, clip: &Program<Clip<T>>) -> Cursor {
    run(cursor, clip).after.unwrap_or(cursor)
}
