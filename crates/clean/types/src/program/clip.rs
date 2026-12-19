use core::marker::PhantomData;

use super::{At, Cursor, Flow, Frames, NoRow, Program, Ran, Step, StepIndex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip<T>(PhantomData<T>);

impl<T: super::Row> super::Family for Clip<T> {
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

impl<T: super::Row> super::Owner<Clip<T>> for Holds {
    fn frames(&self, hold: &Frames) -> Frames {
        *hold
    }

    fn carry_out(&mut self, _own: &NoRow) -> Flow {
        Flow::End
    }
}

#[must_use]
pub const fn show<T: super::Row>(shows: T, hold: Frames) -> Step<Clip<T>> {
    Step::Show { shows, hold }
}

pub fn run<T: super::Row>(cursor: Cursor, clip: &Program<Clip<T>>) -> Ran<'_, Clip<T>> {
    super::run(cursor, clip, &mut Holds)
}

/// Checks a saved cursor against a validated fixed-hold clip.
///
/// Such a clip has one or more shows followed by `End` or a jump back to the first show.
/// The cursor must be at `START` or on a show within its hold. Its repeat counter must be
/// empty. General programs can carry a repeat counter while a counted repeat is in progress.
#[must_use]
pub fn admits<T: super::Row>(cursor: Cursor, clip: &Program<Clip<T>>) -> bool {
    match cursor.at {
        At::Before(_) => cursor == START,
        At::On(step) => {
            cursor.counter.is_none()
                && matches!(
                    clip.0.get(step.0),
                    Some(Step::Show { hold, .. }) if cursor.hold <= *hold
                )
        }
    }
}
