//! "The shared steps' cases" of the blocks' spec: each case one frame of a program of an invented
//! family, whose shows are letters, whose holds are frames, whose signal and spawn are letters and
//! whose one own step, `own`, the owner answers as the case says.

use super::*;

/// The cases' family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Letters;

/// The cases' one step of their family's own, `own`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Own;

impl Family for Letters {
    type Shows = char;
    type Hold = Frames;
    type Signal = char;
    type Spawn = char;
    type Own = Own;
}

/// How the cases' owner turns a show's hold into frames.
#[derive(Clone, Copy)]
enum Holds {
    /// As they are.
    AsGiven,
    /// A hold is twice its frames.
    Twice,
}

/// The cases' owner: how it answers `own`, if the case asks it (`None`, "any", where it never
/// does), how it turns holds into frames, and how many times it carried out `own`.
struct Answering {
    answer: Option<Flow>,
    holds: Holds,
    carried_out: u32,
}

impl Owner<Letters> for Answering {
    fn frames(&self, hold: &Frames) -> Frames {
        match self.holds {
            Holds::AsGiven => *hold,
            Holds::Twice => frames(hold.get().checked_mul(2).expect("a hold doubled")),
        }
    }

    fn carry_out(&mut self, Own: &Own) -> Flow {
        self.carried_out = self.carried_out.checked_add(1).expect("few times");
        self.answer.expect("the case asks the owner nothing")
    }
}

/// An owner the case never asks, taking holds as they are.
const fn any() -> Answering {
    answers(None, Holds::AsGiven)
}

/// An owner answering `own` with `flow`, taking holds as they are.
const fn answering(flow: Flow) -> Answering {
    answers(Some(flow), Holds::AsGiven)
}

const fn answers(answer: Option<Flow>, holds: Holds) -> Answering {
    Answering {
        answer,
        holds,
        carried_out: 0,
    }
}

/// What a case hands out: `A@k`, a signal or a spawn.
#[derive(Debug, PartialEq, Eq)]
enum Handed {
    Show(char, usize),
    Signal(char),
    Spawn(char),
}

fn handed(event: &Event<'_, Letters>) -> Handed {
    match event {
        Event::Show { step, shows } => Handed::Show(**shows, step.0),
        Event::Signal(signal) => Handed::Signal(**signal),
        Event::Spawn(spawn) => Handed::Spawn(**spawn),
    }
}

fn frames(count: u16) -> Frames {
    Frames::new(count).expect("a hold of 1 to 65,535")
}

fn times(count: u16) -> Times {
    Times::new(count).expect("a count of 1 to 65,535")
}

fn show(letter: char, hold: u16) -> Step<Letters> {
    Step::Show {
        shows: letter,
        hold: frames(hold),
    }
}

const fn goto(step: usize) -> Step<Letters> {
    Step::Goto(StepIndex(step))
}

fn repeat(from: usize, count: u16) -> Step<Letters> {
    Step::Repeat {
        from: StepIndex(from),
        times: times(count),
    }
}

const fn signal() -> Step<Letters> {
    Step::Signal('s')
}

const fn spawn() -> Step<Letters> {
    Step::Spawn('x')
}

const fn own() -> Step<Letters> {
    Step::Family(Own)
}

/// A cursor on step `step`, holding `hold`, with the count `count` or none.
fn on(step: usize, hold: u16, count: Option<u16>) -> Cursor {
    Cursor {
        at: At::On(StepIndex(step)),
        hold: frames(hold),
        counter: count.map(times),
    }
}

/// A cursor before step `step`, holding `hold`, with the count `count` or none.
fn before(step: usize, hold: u16, count: Option<u16>) -> Cursor {
    Cursor {
        at: At::Before(StepIndex(step)),
        hold: frames(hold),
        counter: count.map(times),
    }
}

/// R: 0 show `A` 1; 1 signal `s`; 2 repeat from 0, 3 times; 3 show `B` 4.
fn program_r() -> Vec<Step<Letters>> {
    vec![show('A', 1), signal(), repeat(0, 3), show('B', 4)]
}

/// O: 0 show `A` 3; 1 `own`; 2 repeat from 0, 2 times; 3 show `B` 2.
fn program_o() -> Vec<Step<Letters>> {
    vec![show('A', 3), own(), repeat(0, 2), show('B', 2)]
}

/// One frame of `steps` from `cursor`, with `owner`: the cursor after it (`None`, "ended"), what
/// it handed out and how many times the owner carried out `own`.
fn case(
    steps: Vec<Step<Letters>>,
    cursor: Cursor,
    mut owner: Answering,
    after: Option<Cursor>,
    expected: &[Handed],
    carried_out: u32,
) {
    let program = Program(steps);
    let ran = run(cursor, &program, &mut owner);
    assert_eq!(ran.after, after, "the cursor after");
    let given: Vec<Handed> = ran.handed.iter().map(handed).collect();
    assert_eq!(given, expected, "what was handed out");
    assert_eq!(owner.carried_out, carried_out, "times own was carried out");
}

/// `PR-go-on`.
#[test]
fn pr_go_on() {
    case(
        vec![show('A', 2), goto(0)],
        on(0, 1, Some(1)),
        any(),
        Some(on(0, 2, Some(1))),
        &[Handed::Show('A', 0)],
        0,
    );
}

/// `PR-go-on-past-end`.
#[test]
fn pr_go_on_past_end() {
    case(
        vec![show('A', 1), goto(5)],
        on(0, 1, None),
        any(),
        None,
        &[],
        0,
    );
}

/// `PR-past-last`.
#[test]
fn pr_past_last() {
    case(vec![show('A', 1)], on(0, 1, None), any(), None, &[], 0);
}

/// `PR-never-holds`.
#[test]
fn pr_never_holds() {
    case(
        vec![show('A', 1), goto(2), goto(1)],
        on(0, 1, None),
        any(),
        None,
        &[],
        0,
    );
}

/// `PR-repeat-starts`: the repeat finds no count and starts one.
#[test]
fn pr_repeat_starts() {
    case(
        program_r(),
        on(0, 1, None),
        any(),
        Some(on(0, 1, Some(2))),
        &[Handed::Signal('s'), Handed::Show('A', 0)],
        0,
    );
}

/// `PR-repeat-again`.
#[test]
fn pr_repeat_again() {
    case(
        program_r(),
        on(0, 1, Some(2)),
        any(),
        Some(on(0, 1, Some(1))),
        &[Handed::Signal('s'), Handed::Show('A', 0)],
        0,
    );
}

/// `PR-repeat-last`.
#[test]
fn pr_repeat_last() {
    case(
        program_r(),
        on(0, 1, Some(1)),
        any(),
        Some(on(3, 4, None)),
        &[Handed::Signal('s'), Handed::Show('B', 3)],
        0,
    );
}

/// `PR-repeat-once`.
#[test]
fn pr_repeat_once() {
    case(
        vec![show('A', 1), repeat(0, 1), show('B', 4)],
        on(0, 1, None),
        any(),
        Some(on(2, 4, None)),
        &[Handed::Show('B', 2)],
        0,
    );
}

/// `PR-repeat-no-hold`.
#[test]
fn pr_repeat_no_hold() {
    case(
        vec![show('A', 1), repeat(1, 65_535), show('B', 2)],
        on(0, 1, None),
        any(),
        Some(on(2, 2, None)),
        &[Handed::Show('B', 2)],
        0,
    );
}

/// `PR-spawn`.
#[test]
fn pr_spawn() {
    case(
        vec![show('A', 1), spawn(), show('B', 2)],
        on(0, 1, None),
        any(),
        Some(on(2, 2, None)),
        &[Handed::Spawn('x'), Handed::Show('B', 2)],
        0,
    );
}

/// `PR-own-next`.
#[test]
fn pr_own_next() {
    case(
        program_o(),
        on(0, 1, Some(1)),
        answering(Flow::Next),
        Some(on(3, 2, None)),
        &[Handed::Show('B', 3)],
        1,
    );
}

/// `PR-own-goto`.
#[test]
fn pr_own_goto() {
    case(
        program_o(),
        on(0, 1, None),
        answering(Flow::Goto(StepIndex(3))),
        Some(on(3, 2, None)),
        &[Handed::Show('B', 3)],
        1,
    );
}

/// `PR-own-hold`.
#[test]
fn pr_own_hold() {
    case(
        program_o(),
        on(0, 1, Some(1)),
        answers(Some(Flow::Hold(frames(5))), Holds::Twice),
        Some(on(1, 5, Some(1))),
        &[],
        1,
    );
}

/// `PR-own-hold-counts`.
#[test]
fn pr_own_hold_counts() {
    case(
        program_o(),
        on(1, 5, Some(1)),
        any(),
        Some(on(1, 4, Some(1))),
        &[],
        0,
    );
}

/// `PR-own-stay`.
#[test]
fn pr_own_stay() {
    case(
        program_o(),
        on(0, 1, Some(1)),
        answering(Flow::Stay),
        Some(before(1, 1, Some(1))),
        &[],
        1,
    );
}

/// `PR-own-stay-again`.
#[test]
fn pr_own_stay_again() {
    case(
        program_o(),
        before(1, 1, Some(1)),
        answering(Flow::Next),
        Some(on(3, 2, None)),
        &[Handed::Show('B', 3)],
        1,
    );
}

/// `PR-own-end`.
#[test]
fn pr_own_end() {
    case(
        program_o(),
        on(0, 1, Some(1)),
        answering(Flow::End),
        None,
        &[],
        1,
    );
}

/// `PR-hold-by-owner`.
#[test]
fn pr_hold_by_owner() {
    case(
        vec![show('A', 1), show('B', 3)],
        on(0, 1, None),
        answers(None, Holds::Twice),
        Some(on(1, 6, None)),
        &[Handed::Show('B', 1)],
        0,
    );
}

/// `PR-before-counts`.
#[test]
fn pr_before_counts() {
    case(
        vec![signal(), show('A', 2)],
        before(1, 3, None),
        any(),
        Some(before(1, 2, None)),
        &[],
        0,
    );
}

/// `PR-showing-show`.
#[test]
fn pr_showing_show() {
    assert_eq!(Program(program_o()).showing(on(0, 2, None)), Some(&'A'));
}

/// `PR-showing-before`.
#[test]
fn pr_showing_before() {
    assert_eq!(Program(program_o()).showing(before(0, 1, None)), None);
}

/// `PR-showing-own`.
#[test]
fn pr_showing_own() {
    assert_eq!(Program(program_o()).showing(on(1, 5, Some(1))), None);
}

#[test]
fn a_hold_and_a_count_are_1_to_65535_and_the_last_has_none_after_it() {
    assert_eq!(Frames::new(0), None);
    assert_eq!(Times::new(0), None);
    assert_eq!(Frames::ONE.less_one(), None);
    assert_eq!(times(1).less_one(), None);
    assert_eq!(frames(u16::MAX).less_one(), Some(frames(65_534)));
    assert_eq!(times(2).less_one(), Some(times(1)));
}
