use types::program::clip::{Clip, START, run};
use types::program::{self, At, Cursor, Frames, Program, Step, StepIndex};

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

fn leading_holds<T: program::Row>(clip: &Program<Clip<T>>) -> Vec<u16> {
    clip.steps()
        .iter()
        .map_while(|step| match step {
            Step::Show { hold, .. } => Some(hold.get()),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        })
        .collect()
}

#[must_use]
pub fn at_age<T: program::Row>(clip: &Program<Clip<T>>, age: u16) -> Option<Cursor> {
    use core::ops::ControlFlow;

    let mut holds = leading_holds(clip).into_iter().enumerate();
    let search = holds.try_fold(age, |left, (index, span)| match left.checked_sub(span) {
        Some(next) => ControlFlow::Continue(next),
        None => {
            let frame = span.checked_sub(left).and_then(Frames::new);
            ControlFlow::Break(frame.map(|hold| Cursor {
                at: At::On(StepIndex(index)),
                hold,
                counter: None,
            }))
        }
    });
    match search {
        ControlFlow::Break(cursor) => cursor,
        ControlFlow::Continue(_) => None,
    }
}

#[must_use]
pub fn age<T: program::Row>(cursor: Cursor, clip: &Program<Clip<T>>) -> Option<u16> {
    let At::On(StepIndex(index)) = cursor.at else {
        return None;
    };
    let None = cursor.counter else {
        return None;
    };
    let mut holds = leading_holds(clip).into_iter();
    let preceding = holds
        .by_ref()
        .take(index)
        .try_fold(0_u16, u16::checked_add)?;
    let spent = holds.next()?.checked_sub(cursor.hold.get())?;
    preceding.checked_add(spent)
}
