use types::intro::{Progress, StepAt, TextPlace};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureName(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letter {
    pub glyph: char,
    pub at: TextPlace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shows {
    Nothing,
    Image(PictureName),
    Text(Letter),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    PageFive,
    PageFour,
    WaitForDelivery,
    WaitForExamination,
    WaitForPress,
    WaitForPressThenFight,
    WaitForDiscovery,
    CaretBlinks,
    Finish,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Show { shows: Shows, hold: u16 },
    Back(usize),
    Repeat { from: usize, times: u16 },
    Hand(Signal),
    End,
}

pub type Script = Vec<Step>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub progress: Option<Progress>,
    pub began: Option<usize>,
    pub signals: Vec<Signal>,
}

#[must_use]
pub fn run(progress: Progress, script: &[Step]) -> Ran {
    if progress.hold > 1 {
        return Ran {
            progress: Some(Progress {
                hold: progress.hold.wrapping_sub(1),
                ..progress
            }),
            began: None,
            signals: Vec::new(),
        };
    }
    let mut at = after(progress.step);
    let mut repeat_left = progress.repeat_left;
    let mut signals = Vec::new();
    loop {
        match script.get(at) {
            Some(Step::Show { hold, .. }) => {
                let progress = Progress {
                    step: StepAt::Step(at),
                    hold: *hold,
                    repeat_left,
                };
                return Ran {
                    progress: Some(progress),
                    began: Some(at),
                    signals,
                };
            }
            Some(Step::Back(to)) => at = *to,
            Some(Step::Repeat { from, times }) => {
                (at, repeat_left) = repeat(at, *from, repeat_left.unwrap_or(*times));
            }
            Some(Step::Hand(signal)) => {
                signals.push(*signal);
                at = at.wrapping_add(1);
            }
            Some(Step::End) | None => {
                return Ran {
                    progress: None,
                    began: None,
                    signals,
                };
            }
        }
    }
}

const fn after(step: StepAt) -> usize {
    match step {
        StepAt::Start => 0,
        StepAt::Step(at) => at.wrapping_add(1),
    }
}

const fn repeat(at: usize, from: usize, left: u16) -> (usize, Option<u16>) {
    if left > 1 {
        (from, Some(left.wrapping_sub(1)))
    } else {
        (at.wrapping_add(1), None)
    }
}

#[must_use]
pub fn showing(progress: Progress, script: &[Step]) -> &Shows {
    let current = match progress.step {
        StepAt::Start => None,
        StepAt::Step(at) => script.get(at),
    };
    match current {
        Some(Step::Show { shows, .. }) => shows,
        Some(Step::Back(_) | Step::Repeat { .. } | Step::Hand(_) | Step::End) | None => {
            &Shows::Nothing
        }
    }
}
