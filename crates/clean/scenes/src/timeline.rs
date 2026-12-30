use render::light::{FadeCount, FadeRow, Progress, ScreenLight};
use serde::{Deserialize, Serialize};
use sound::{MusicReply, MusicRequest, MusicWaiting};
use types::program::{self, At, Cursor, Flow, Frames, StepIndex};
use types::{ControllerButton, Set};

use crate::cut::CutEnd;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineLight {
    pub light: ScreenLight,
    pub fade_count: FadeCount,
}

impl TimelineLight {
    #[must_use]
    pub const fn unpaced(light: ScreenLight) -> Self {
        Self {
            light,
            fade_count: FadeCount::ZERO,
        }
    }

    pub const fn show(&mut self, light: ScreenLight) {
        self.light = light;
    }

    pub const fn begin_fade(&mut self, count: FadeCount) {
        self.fade_count = count;
    }

    const fn showing(self, light: ScreenLight) -> Self {
        Self { light, ..self }
    }

    const fn fade(&mut self, row: FadeRow) -> Progress {
        let fading = render::light::fade(self.light, self.fade_count, row);
        self.light = fading.light;
        self.fade_count = fading.count;
        fading.progress
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineState {
    pub position: Cursor,
    pub display: TimelineLight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelinePosition<T> {
    At(Cursor),
    HandOn(T),
    Exhausted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineReport<T> {
    pub position: TimelinePosition<T>,
    pub display: TimelineLight,
    pub music: Vec<MusicRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineContinuation {
    Here,
    NextOpportunity,
}

impl TimelineContinuation {
    const fn flow(self) -> Flow {
        match self {
            Self::Here => Flow::Next,
            Self::NextOpportunity => Flow::NextOpportunity,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineWork {
    Finished,
    EveryCut,
}

impl TimelineWork {
    const fn can_advance(self, cut: CutEnd) -> bool {
        matches!(self, Self::EveryCut) || !cut.is_unfinished()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelinePhaseProgress {
    Going,
    Done,
    GoTo(StepIndex),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineOpportunity<'a, T> {
    pub work: CutEnd,
    pub pressed: Set<ControllerButton>,
    pub music: Option<&'a MusicReply>,
    pub signal: Option<T>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineHold {
    pub light: ScreenLight,
    pub frames: Option<Frames>,
}

impl TimelineHold {
    #[must_use]
    pub const fn at(self, row: StepIndex, left: u16) -> Option<Cursor> {
        match self.duration().checked_sub(left) {
            None => None,
            Some(0) => Some(before(row)),
            Some(_) => match Frames::new(left.saturating_add(1)) {
                Some(hold) => Some(Cursor {
                    at: At::On(row),
                    hold,
                    counter: None,
                }),
                None => None,
            },
        }
    }

    #[must_use]
    pub const fn remaining(self, row: StepIndex, cursor: Cursor) -> Option<u16> {
        let StepIndex(expected_row) = row;
        let (At::Before(StepIndex(cursor_row)) | At::On(StepIndex(cursor_row))) = cursor.at;
        if cursor.counter.is_some() || cursor_row != expected_row {
            None
        } else {
            match cursor {
                Cursor {
                    at: At::Before(_),
                    hold,
                    ..
                } if hold.get() == 1 => Some(self.duration()),
                Cursor {
                    at: At::On(_),
                    hold,
                    ..
                } if hold.get() <= self.duration() => Some(hold.get().saturating_sub(1)),
                _ => None,
            }
        }
    }

    const fn duration(self) -> u16 {
        match self.frames {
            Some(frames) => frames.get(),
            None => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineWait<T> {
    Press {
        buttons: Set<ControllerButton>,
        otherwise: Option<StepIndex>,
    },
    Music(MusicWaiting),
    Signal {
        when: TimelineWork,
        signal: T,
        light: ScreenLight,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimelineRow<T> {
    Fade(FadeRow, TimelineContinuation),
    Hold(TimelineHold),
    Wait {
        condition: TimelineWait<T>,
        then: TimelineContinuation,
    },
    Music(MusicRequest, TimelineContinuation),
    Phase {
        when: TimelineWork,
        phase: T,
        then: TimelineContinuation,
    },
    HandOn(T),
}

impl<T> TimelineRow<T> {
    const fn work(&self) -> TimelineWork {
        match self {
            &(Self::Wait {
                condition: TimelineWait::Signal { when, .. },
                ..
            }
            | Self::Phase { when, .. }) => when,
            Self::Wait { .. }
            | Self::Fade(..)
            | Self::Hold(_)
            | Self::Music(..)
            | Self::HandOn(_) => TimelineWork::Finished,
        }
    }
}

#[must_use]
pub const fn before(row: StepIndex) -> Cursor {
    Cursor {
        at: At::Before(row),
        hold: Frames::ONE,
        counter: None,
    }
}

#[must_use]
pub fn advance<T: Copy + Eq>(
    rows: &[TimelineRow<T>],
    state: TimelineState,
    opportunity: TimelineOpportunity<'_, T>,
    mut phase: impl FnMut(T, &mut TimelineLight) -> TimelinePhaseProgress,
) -> TimelineReport<T> {
    let mut walk = TimelineTurn {
        rows,
        start: state.position,
        display: state.display,
        opportunity,
        phase: &mut phase,
        music: Vec::new(),
        hand_on: None,
    };
    let position = walk.advance();
    TimelineReport {
        position,
        display: walk.display,
        music: walk.music,
    }
}

struct TimelineTurn<'a, T> {
    rows: &'a [TimelineRow<T>],
    start: Cursor,
    display: TimelineLight,
    opportunity: TimelineOpportunity<'a, T>,
    phase: &'a mut dyn FnMut(T, &mut TimelineLight) -> TimelinePhaseProgress,
    music: Vec<MusicRequest>,
    hand_on: Option<T>,
}

impl<T: Copy + Eq> TimelineTurn<'_, T> {
    fn advance(&mut self) -> TimelinePosition<T> {
        let Some(row) = self.current_row() else {
            return TimelinePosition::Exhausted;
        };
        if row.work().can_advance(self.opportunity.work) {
            self.display = self.held_display(row);
            self.run_rows()
        } else {
            TimelinePosition::At(self.start)
        }
    }

    const fn held_display(&self, row: &TimelineRow<T>) -> TimelineLight {
        match (self.start.at, row) {
            (At::On(_), TimelineRow::Hold(hold)) => self.display.showing(hold.light),
            _ => self.display,
        }
    }

    fn run_rows(&mut self) -> TimelinePosition<T> {
        let after = program::run_family(self.start, self.rows, |index, instruction| {
            self.carry_out(index, instruction)
        });
        match (after, self.hand_on) {
            (_, Some(hand_on)) => TimelinePosition::HandOn(hand_on),
            (Some(cursor), None) => TimelinePosition::At(cursor),
            (None, None) => TimelinePosition::Exhausted,
        }
    }

    fn row_before(&self, index: StepIndex) -> Option<&TimelineRow<T>> {
        let StepIndex(ordinal) = index;
        if self.start == before(index) {
            self.rows.get(ordinal)
        } else {
            None
        }
    }

    fn current_row(&self) -> Option<&TimelineRow<T>> {
        let row_at = |StepIndex(ordinal)| self.rows.get(ordinal);
        match self.start.at {
            At::Before(index) => self.row_before(index),
            At::On(index) => row_at(index).filter(
                |row| matches!(row, TimelineRow::Hold(hold) if hold.remaining(index, self.start).is_some()),
            ),
        }
    }

    const fn fade(&mut self, row: FadeRow, then: TimelineContinuation) -> Flow {
        match self.display.fade(row) {
            Progress::Going => Flow::Stay,
            Progress::Done => then.flow(),
        }
    }

    fn hold(&mut self, index: StepIndex, hold: TimelineHold) -> Flow {
        self.display = self.display.showing(hold.light);
        match hold.frames {
            Some(frames) => self.held(index, frames),
            None => Flow::Next,
        }
    }

    fn held(&self, index: StepIndex, frames: Frames) -> Flow {
        if self.start.at == At::Before(index) {
            Flow::Hold(frames)
        } else {
            Flow::Stay
        }
    }

    fn wait(&mut self, condition: TimelineWait<T>, then: TimelineContinuation) -> Flow {
        match condition {
            TimelineWait::Press { buttons, otherwise } => {
                self.wait_for_press(buttons, otherwise, then)
            }
            TimelineWait::Music(waiting) => self.wait_for_music(waiting, then),
            TimelineWait::Signal { signal, light, .. } => self.wait_for_signal(signal, light, then),
        }
    }

    fn wait_for_press(
        &self,
        buttons: Set<ControllerButton>,
        otherwise: Option<StepIndex>,
        then: TimelineContinuation,
    ) -> Flow {
        if self.opportunity.pressed.intersects(&buttons) {
            then.flow()
        } else {
            match otherwise {
                Some(index) => Flow::Goto(index),
                None => Flow::Stay,
            }
        }
    }

    fn wait_for_music(&self, waiting: MusicWaiting, then: TimelineContinuation) -> Flow {
        if self.opportunity.music.map(|reply| reply.waiting) == Some(waiting) {
            then.flow()
        } else {
            Flow::Stay
        }
    }

    fn wait_for_signal(
        &mut self,
        signal: T,
        light: ScreenLight,
        then: TimelineContinuation,
    ) -> Flow {
        self.display = self.display.showing(light);
        if self.opportunity.signal == Some(signal) {
            then.flow()
        } else {
            Flow::Stay
        }
    }

    fn carry_out(&mut self, index: StepIndex, row: &TimelineRow<T>) -> Flow {
        if row.work().can_advance(self.opportunity.work) {
            self.carry_out_row(index, row)
        } else {
            Flow::Stay
        }
    }

    fn carry_out_row(&mut self, index: StepIndex, row: &TimelineRow<T>) -> Flow {
        match row {
            &TimelineRow::Fade(fade, then) => self.fade(fade, then),
            &TimelineRow::Hold(hold) => self.hold(index, hold),
            &TimelineRow::Wait { condition, then } => self.wait(condition, then),
            TimelineRow::Music(request, then) => {
                self.music.push(request.clone());
                then.flow()
            }
            &TimelineRow::Phase { phase, then, .. } => match (self.phase)(phase, &mut self.display)
            {
                TimelinePhaseProgress::Going => Flow::Stay,
                TimelinePhaseProgress::Done => then.flow(),
                TimelinePhaseProgress::GoTo(destination) => Flow::Goto(destination),
            },
            &TimelineRow::HandOn(hand_on) => {
                self.hand_on = Some(hand_on);
                Flow::End
            }
        }
    }
}
