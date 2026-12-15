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

#[must_use]
pub fn begun<T: program::Row>(clip: &Program<Clip<T>>) -> Option<Cursor> {
    stepped(START, clip)
}

#[must_use]
pub fn stepped<T: program::Row>(cursor: Cursor, clip: &Program<Clip<T>>) -> Option<Cursor> {
    run(cursor, clip).after
}

fn leading_holds<T: program::Row>(clip: &Program<Clip<T>>) -> impl Iterator<Item = u16> + '_ {
    clip.0.iter().map_while(|step| match step {
        Step::Show { hold, .. } => Some(hold.get()),
        Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::Family(_)
        | Step::End => None,
    })
}

#[must_use]
pub fn at_age<T: program::Row>(clip: &Program<Clip<T>>, age: u16) -> Option<Cursor> {
    let mut before = 0_u16;
    for (index, hold) in leading_holds(clip).enumerate() {
        let after = before.checked_add(hold)?;
        if age < after {
            return Some(Cursor {
                at: At::On(StepIndex(index)),
                hold: Frames::new(after.checked_sub(age)?)?,
                counter: None,
            });
        }
        before = after;
    }
    None
}

#[must_use]
pub fn age<T: program::Row>(cursor: Cursor, clip: &Program<Clip<T>>) -> Option<u16> {
    let At::On(StepIndex(index)) = cursor.at else {
        return None;
    };
    if cursor.counter.is_some() {
        return None;
    }
    let mut holds = leading_holds(clip);
    let preceding = holds
        .by_ref()
        .take(index)
        .try_fold(0_u16, u16::checked_add)?;
    let spent = holds.next()?.checked_sub(cursor.hold.get())?;
    preceding.checked_add(spent)
}
