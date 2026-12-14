use super::*;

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

fn program_r() -> Vec<Step<Letters>> {
    vec![show('A', 1), signal(), repeat(0, 3), show('B', 4)]
}

fn program_o() -> Vec<Step<Letters>> {
    vec![show('A', 3), own(), repeat(0, 2), show('B', 2)]
}

/// What a case runs: the program's steps, the cursor it starts from and the owner it asks.
struct Given {
    steps: Vec<Step<Letters>>,
    cursor: Cursor,
    owner: Answering,
}

/// What a case expects to see: the cursor after, the events handed out in order, and how many
/// times the owner carried out its own step.
struct Seen {
    after: Option<Cursor>,
    handed: &'static [Handed],
    carried_out: u32,
}

fn case(given: Given, seen: &Seen) {
    let Given {
        steps,
        cursor,
        mut owner,
    } = given;
    let program = Program(steps);
    let ran = run(cursor, &program, &mut owner);
    assert_eq!(ran.after, seen.after, "the cursor after");
    let handed_out: Vec<Handed> = ran.handed.iter().map(handed).collect();
    assert_eq!(handed_out, seen.handed, "what was handed out");
    assert_eq!(
        owner.carried_out, seen.carried_out,
        "times own was carried out"
    );
}

#[test]
fn pr_go_on() {
    case(
        Given {
            steps: vec![show('A', 2), goto(0)],
            cursor: on(0, 1, Some(1)),
            owner: any(),
        },
        &Seen {
            after: Some(on(0, 2, Some(1))),
            handed: &[Handed::Show('A', 0)],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_go_on_past_end() {
    case(
        Given {
            steps: vec![show('A', 1), goto(5)],
            cursor: on(0, 1, None),
            owner: any(),
        },
        &Seen {
            after: None,
            handed: &[],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_past_last() {
    case(
        Given {
            steps: vec![show('A', 1)],
            cursor: on(0, 1, None),
            owner: any(),
        },
        &Seen {
            after: None,
            handed: &[],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_never_holds() {
    case(
        Given {
            steps: vec![show('A', 1), goto(2), goto(1)],
            cursor: on(0, 1, None),
            owner: any(),
        },
        &Seen {
            after: None,
            handed: &[],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_repeat_starts() {
    case(
        Given {
            steps: program_r(),
            cursor: on(0, 1, None),
            owner: any(),
        },
        &Seen {
            after: Some(on(0, 1, Some(2))),
            handed: &[Handed::Signal('s'), Handed::Show('A', 0)],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_repeat_again() {
    case(
        Given {
            steps: program_r(),
            cursor: on(0, 1, Some(2)),
            owner: any(),
        },
        &Seen {
            after: Some(on(0, 1, Some(1))),
            handed: &[Handed::Signal('s'), Handed::Show('A', 0)],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_repeat_last() {
    case(
        Given {
            steps: program_r(),
            cursor: on(0, 1, Some(1)),
            owner: any(),
        },
        &Seen {
            after: Some(on(3, 4, None)),
            handed: &[Handed::Signal('s'), Handed::Show('B', 3)],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_repeat_once() {
    case(
        Given {
            steps: vec![show('A', 1), repeat(0, 1), show('B', 4)],
            cursor: on(0, 1, None),
            owner: any(),
        },
        &Seen {
            after: Some(on(2, 4, None)),
            handed: &[Handed::Show('B', 2)],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_repeat_no_hold() {
    case(
        Given {
            steps: vec![show('A', 1), repeat(1, 65_535), show('B', 2)],
            cursor: on(0, 1, None),
            owner: any(),
        },
        &Seen {
            after: Some(on(2, 2, None)),
            handed: &[Handed::Show('B', 2)],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_spawn() {
    case(
        Given {
            steps: vec![show('A', 1), spawn(), show('B', 2)],
            cursor: on(0, 1, None),
            owner: any(),
        },
        &Seen {
            after: Some(on(2, 2, None)),
            handed: &[Handed::Spawn('x'), Handed::Show('B', 2)],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_own_next() {
    case(
        Given {
            steps: program_o(),
            cursor: on(0, 1, Some(1)),
            owner: answering(Flow::Next),
        },
        &Seen {
            after: Some(on(3, 2, None)),
            handed: &[Handed::Show('B', 3)],
            carried_out: 1,
        },
    );
}

#[test]
fn pr_own_goto() {
    case(
        Given {
            steps: program_o(),
            cursor: on(0, 1, None),
            owner: answering(Flow::Goto(StepIndex(3))),
        },
        &Seen {
            after: Some(on(3, 2, None)),
            handed: &[Handed::Show('B', 3)],
            carried_out: 1,
        },
    );
}

#[test]
fn pr_own_hold() {
    case(
        Given {
            steps: program_o(),
            cursor: on(0, 1, Some(1)),
            owner: answers(Some(Flow::Hold(frames(5))), Holds::Twice),
        },
        &Seen {
            after: Some(on(1, 5, Some(1))),
            handed: &[],
            carried_out: 1,
        },
    );
}

#[test]
fn pr_own_hold_counts() {
    case(
        Given {
            steps: program_o(),
            cursor: on(1, 5, Some(1)),
            owner: any(),
        },
        &Seen {
            after: Some(on(1, 4, Some(1))),
            handed: &[],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_own_stay() {
    case(
        Given {
            steps: program_o(),
            cursor: on(0, 1, Some(1)),
            owner: answering(Flow::Stay),
        },
        &Seen {
            after: Some(before(1, 1, Some(1))),
            handed: &[],
            carried_out: 1,
        },
    );
}

#[test]
fn pr_own_stay_again() {
    case(
        Given {
            steps: program_o(),
            cursor: before(1, 1, Some(1)),
            owner: answering(Flow::Next),
        },
        &Seen {
            after: Some(on(3, 2, None)),
            handed: &[Handed::Show('B', 3)],
            carried_out: 1,
        },
    );
}

#[test]
fn pr_own_end() {
    case(
        Given {
            steps: program_o(),
            cursor: on(0, 1, Some(1)),
            owner: answering(Flow::End),
        },
        &Seen {
            after: None,
            handed: &[],
            carried_out: 1,
        },
    );
}

#[test]
fn pr_hold_by_owner() {
    case(
        Given {
            steps: vec![show('A', 1), show('B', 3)],
            cursor: on(0, 1, None),
            owner: answers(None, Holds::Twice),
        },
        &Seen {
            after: Some(on(1, 6, None)),
            handed: &[Handed::Show('B', 1)],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_before_counts() {
    case(
        Given {
            steps: vec![signal(), show('A', 2)],
            cursor: before(1, 3, None),
            owner: any(),
        },
        &Seen {
            after: Some(before(1, 2, None)),
            handed: &[],
            carried_out: 0,
        },
    );
}

#[test]
fn pr_showing_show() {
    assert_eq!(Program(program_o()).showing(on(0, 2, None)), Some(&'A'));
}

#[test]
fn pr_showing_before() {
    assert_eq!(Program(program_o()).showing(before(0, 1, None)), None);
}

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
