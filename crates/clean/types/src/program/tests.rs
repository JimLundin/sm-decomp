use super::{
    At, Cursor, Debug, Deserialize, Event, Family, Flow, Frames, Owner, Program, Serialize, Step,
    StepIndex, Times, run,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Letters;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Own;

impl Family for Letters {
    type Shows = char;
    type Hold = Frames;
    type Signal = char;
    type Spawn = char;
    type Own = Own;
}

#[derive(Clone, Copy)]
enum Holds {
    AsGiven,
    Twice,
}

struct Answering {
    answer: Option<Flow>,
    holds: Holds,
    carried_out: u32,
}

impl Owner<Letters> for Answering {
    fn frames(&self, &hold: &Frames) -> Frames {
        match self.holds {
            Holds::AsGiven => hold,
            Holds::Twice => frames(hold.get().checked_mul(2).expect("a hold doubled")),
        }
    }

    fn carry_out(&mut self, Own: &Own) -> Flow {
        self.carried_out = self.carried_out.checked_add(1).expect("few times");
        self.answer.expect("the case asks the owner nothing")
    }
}

const fn any() -> Answering {
    answers(None, Holds::AsGiven)
}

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

#[derive(Debug, PartialEq, Eq)]
enum Handed {
    Show(char, usize),
    Signal(char),
    Spawn(char),
}

fn handed(event: Event<'_, Letters>) -> Handed {
    match event {
        Event::Show {
            step: StepIndex(step),
            shows: &shows,
        } => Handed::Show(shows, step),
        Event::Signal(&signal) => Handed::Signal(signal),
        Event::Spawn(&spawn) => Handed::Spawn(spawn),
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

fn on(step: usize, hold: u16, count: Option<u16>) -> Cursor {
    Cursor {
        at: At::On(StepIndex(step)),
        hold: frames(hold),
        counter: count.map(times),
    }
}

fn before(step: usize, hold: u16, count: Option<u16>) -> Cursor {
    Cursor {
        at: At::Before(StepIndex(step)),
        hold: frames(hold),
        counter: count.map(times),
    }
}

fn program_r() -> Program<Letters> {
    Program(Vec::from([
        show('A', 1),
        signal(),
        repeat(0, 3),
        show('B', 4),
    ]))
}

fn program_o() -> Program<Letters> {
    Program(Vec::from([show('A', 3), own(), repeat(0, 2), show('B', 2)]))
}

struct ExpectedRun<const N: usize> {
    after: Option<Cursor>,
    handed: [Handed; N],
    owner_calls: u32,
}

fn case<const N: usize>(
    program: &Program<Letters>,
    cursor: Cursor,
    mut owner: Answering,
    ExpectedRun {
        after,
        handed: expected_events,
        owner_calls: carried_out,
    }: ExpectedRun<N>,
) {
    let ran = run(cursor, program, &mut owner);
    assert_eq!(ran.after, after, "the cursor after");
    let given: Vec<Handed> = ran.handed.iter().copied().map(handed).collect();
    let expected = expected_events.as_slice();
    assert_eq!(given, expected, "what was handed out");
    assert_eq!(owner.carried_out, carried_out, "times own was carried out");
}

#[test]
fn pr_go_on() {
    case(
        &Program(Vec::from([show('A', 2), goto(0)])),
        on(0, 1, Some(1)),
        any(),
        ExpectedRun {
            after: Some(on(0, 2, Some(1))),
            handed: [Handed::Show('A', 0)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_go_on_past_end() {
    case(
        &Program(Vec::from([show('A', 1), goto(5)])),
        on(0, 1, None),
        any(),
        ExpectedRun {
            after: None,
            handed: [],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_past_last() {
    case(
        &Program(Vec::from([show('A', 1)])),
        on(0, 1, None),
        any(),
        ExpectedRun {
            after: None,
            handed: [],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_never_holds() {
    case(
        &Program(Vec::from([show('A', 1), goto(2), goto(1)])),
        on(0, 1, None),
        any(),
        ExpectedRun {
            after: None,
            handed: [],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_repeat_starts() {
    case(
        &program_r(),
        on(0, 1, None),
        any(),
        ExpectedRun {
            after: Some(on(0, 1, Some(2))),
            handed: [Handed::Signal('s'), Handed::Show('A', 0)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_repeat_again() {
    case(
        &program_r(),
        on(0, 1, Some(2)),
        any(),
        ExpectedRun {
            after: Some(on(0, 1, Some(1))),
            handed: [Handed::Signal('s'), Handed::Show('A', 0)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_repeat_last() {
    case(
        &program_r(),
        on(0, 1, Some(1)),
        any(),
        ExpectedRun {
            after: Some(on(3, 4, None)),
            handed: [Handed::Signal('s'), Handed::Show('B', 3)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_repeat_once() {
    case(
        &Program(Vec::from([show('A', 1), repeat(0, 1), show('B', 4)])),
        on(0, 1, None),
        any(),
        ExpectedRun {
            after: Some(on(2, 4, None)),
            handed: [Handed::Show('B', 2)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_repeat_no_hold() {
    case(
        &Program(Vec::from([show('A', 1), repeat(1, 65_535), show('B', 2)])),
        on(0, 1, None),
        any(),
        ExpectedRun {
            after: Some(on(2, 2, None)),
            handed: [Handed::Show('B', 2)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_spawn() {
    case(
        &Program(Vec::from([show('A', 1), spawn(), show('B', 2)])),
        on(0, 1, None),
        any(),
        ExpectedRun {
            after: Some(on(2, 2, None)),
            handed: [Handed::Spawn('x'), Handed::Show('B', 2)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_own_next() {
    case(
        &program_o(),
        on(0, 1, Some(1)),
        answering(Flow::Next),
        ExpectedRun {
            after: Some(on(3, 2, None)),
            handed: [Handed::Show('B', 3)],
            owner_calls: 1,
        },
    );
}

#[test]
fn pr_own_next_opportunity_and_resumes() {
    let program = program_o();
    let mut owner = answering(Flow::NextOpportunity);
    let deferred = run(on(0, 1, Some(1)), &program, &mut owner);
    assert_eq!(deferred.after, Some(before(2, 1, Some(1))));
    assert_eq!(deferred.handed, []);
    assert_eq!(owner.carried_out, 1);
    case(
        &program,
        deferred.after.expect("the next opportunity"),
        any(),
        ExpectedRun {
            after: Some(on(3, 2, None)),
            handed: [Handed::Show('B', 3)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_own_goto() {
    case(
        &program_o(),
        on(0, 1, None),
        answering(Flow::Goto(StepIndex(3))),
        ExpectedRun {
            after: Some(on(3, 2, None)),
            handed: [Handed::Show('B', 3)],
            owner_calls: 1,
        },
    );
}

#[test]
fn pr_own_hold() {
    case(
        &program_o(),
        on(0, 1, Some(1)),
        answers(Some(Flow::Hold(frames(5))), Holds::Twice),
        ExpectedRun {
            after: Some(on(1, 5, Some(1))),
            handed: [],
            owner_calls: 1,
        },
    );
}

#[test]
fn pr_own_hold_counts() {
    case(
        &program_o(),
        on(1, 5, Some(1)),
        any(),
        ExpectedRun {
            after: Some(on(1, 4, Some(1))),
            handed: [],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_own_stay() {
    case(
        &program_o(),
        on(0, 1, Some(1)),
        answering(Flow::Stay),
        ExpectedRun {
            after: Some(before(1, 1, Some(1))),
            handed: [],
            owner_calls: 1,
        },
    );
}

#[test]
fn pr_own_stay_again() {
    case(
        &program_o(),
        before(1, 1, Some(1)),
        answering(Flow::Next),
        ExpectedRun {
            after: Some(on(3, 2, None)),
            handed: [Handed::Show('B', 3)],
            owner_calls: 1,
        },
    );
}

#[test]
fn pr_own_end() {
    case(
        &program_o(),
        on(0, 1, Some(1)),
        answering(Flow::End),
        ExpectedRun {
            after: None,
            handed: [],
            owner_calls: 1,
        },
    );
}

#[test]
fn pr_hold_by_owner() {
    case(
        &Program(Vec::from([show('A', 1), show('B', 3)])),
        on(0, 1, None),
        answers(None, Holds::Twice),
        ExpectedRun {
            after: Some(on(1, 6, None)),
            handed: [Handed::Show('B', 1)],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_before_counts() {
    case(
        &Program(Vec::from([signal(), show('A', 2)])),
        before(1, 3, None),
        any(),
        ExpectedRun {
            after: Some(before(1, 2, None)),
            handed: [],
            owner_calls: 0,
        },
    );
}

#[test]
fn pr_showing_show() {
    assert_eq!(program_o().showing(on(0, 2, None)), Some(&'A'));
}

#[test]
fn pr_showing_before() {
    assert_eq!(program_o().showing(before(0, 1, None)), None);
}

#[test]
fn pr_showing_own() {
    assert_eq!(program_o().showing(on(1, 5, Some(1))), None);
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
