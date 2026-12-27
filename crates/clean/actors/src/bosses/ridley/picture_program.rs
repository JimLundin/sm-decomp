use serde::{Deserialize, Serialize};
use types::Pair;
use types::program::{self, At, Cursor, Event, Flow, Frames, NoRow, Program, Step, StepIndex};

use crate::bosses::ridley::roar::RidleyLook;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoarPresence {
    Quiet,
    Voiced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RidleyPictureShow {
    pub look: RidleyLook,
    pub roaring: RoarPresence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PictureHold {
    Timed(Frames),
    Settled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PictureSignal {
    Roar,
    Hop(Pair<i16>),
    Lift(i16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureFamily;

impl program::Family for PictureFamily {
    type Shows = RidleyPictureShow;
    type Hold = PictureHold;
    type Signal = PictureSignal;
    type Spawn = NoRow;
    type Own = NoRow;
}

impl program::Owner<Self> for PictureFamily {
    fn frames(&self, hold: &PictureHold) -> Frames {
        match *hold {
            PictureHold::Timed(frames) => frames,
            PictureHold::Settled => Frames::ONE,
        }
    }

    fn carry_out(&mut self, _: &NoRow) -> Flow {
        Flow::End
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PictureProgramKind {
    Roar,
    Takeoff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PictureProgress {
    Timed(Cursor),
    Settled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RidleyPicture {
    pub program: PictureProgramKind,
    pub progress: PictureProgress,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RidleyPictureRows")]
pub struct RidleyPictures {
    roar_picture: RidleyPictureProgram,
    takeoff_picture: RidleyPictureProgram,
}

#[derive(Deserialize)]
#[serde(rename = "RidleyPictures")]
struct RidleyPictureRows {
    roar_picture: PictureRows,
    takeoff_picture: PictureRows,
}

#[derive(Deserialize)]
#[serde(rename = "RidleyPictureProgram")]
struct PictureRows {
    rows: Program<PictureFamily>,
}

impl TryFrom<RidleyPictureRows> for RidleyPictures {
    type Error = &'static str;

    fn try_from(pictures: RidleyPictureRows) -> Result<Self, Self::Error> {
        Self::new(pictures.roar_picture.rows, pictures.takeoff_picture.rows)
            .ok_or("invalid Ridley picture programs")
    }
}

impl RidleyPictures {
    pub(super) const fn selected(&self, kind: PictureProgramKind) -> PictureSelection<'_> {
        PictureSelection {
            kind,
            program: self.program(kind),
        }
    }

    #[must_use]
    pub fn new(roar: Program<PictureFamily>, takeoff: Program<PictureFamily>) -> Option<Self> {
        if !is_roar_sequence(&roar) {
            return None;
        }
        let lift_show = lift_show(&takeoff)?;
        Some(Self {
            roar_picture: RidleyPictureProgram {
                rows: roar,
                lift_show: None,
            },
            takeoff_picture: RidleyPictureProgram {
                rows: takeoff,
                lift_show: Some(lift_show),
            },
        })
    }

    #[must_use]
    pub const fn program(&self, kind: PictureProgramKind) -> &RidleyPictureProgram {
        match kind {
            PictureProgramKind::Roar => &self.roar_picture,
            PictureProgramKind::Takeoff => &self.takeoff_picture,
        }
    }
}

fn is_roar_sequence(rows: &Program<PictureFamily>) -> bool {
    matches!(
        rows.steps(),
        [
            waiting,
            Step::Signal(PictureSignal::Roar),
            opening,
            later @ ..,
            Step::Show {
                hold: PictureHold::Settled,
                shows: RidleyPictureShow { roaring: RoarPresence::Quiet, .. },
            },
        ] if is_timed_voice(waiting, RoarPresence::Quiet)
            && is_timed_voice(opening, RoarPresence::Voiced)
            && later.iter().all(|row| is_timed_voice(row, RoarPresence::Voiced))
    )
}

fn is_timed_voice(row: &Step<PictureFamily>, presence: RoarPresence) -> bool {
    matches!(row, Step::Show { shows, hold: PictureHold::Timed(_) } if shows.roaring == presence)
}

enum TakeoffSequence {
    BeforeFirstHop,
    BeforeSecondHop,
    BeforeLift,
    Lifted(StepIndex),
}

impl TakeoffSequence {
    const fn accept(self, signal: PictureSignal, following: StepIndex) -> Option<Self> {
        match (self, signal) {
            (Self::BeforeFirstHop, PictureSignal::Hop(_)) => Some(Self::BeforeSecondHop),
            (Self::BeforeSecondHop, PictureSignal::Hop(_)) => Some(Self::BeforeLift),
            (Self::BeforeLift, PictureSignal::Lift(_)) => Some(Self::Lifted(following)),
            _ => None,
        }
    }
}

fn takeoff_prefix(rows: &[Step<PictureFamily>]) -> Option<&[Step<PictureFamily>]> {
    let (
        Step::Show {
            hold: PictureHold::Settled,
            ..
        },
        timed @ [
            Step::Show {
                hold: PictureHold::Timed(_),
                ..
            },
            ..,
        ],
    ) = rows.split_last()?
    else {
        return None;
    };
    Some(timed)
}

fn lift_show(rows: &Program<PictureFamily>) -> Option<StepIndex> {
    let timed = takeoff_prefix(rows.steps())?;
    let sequence = timed.iter().enumerate().skip(1).try_fold(
        TakeoffSequence::BeforeFirstHop,
        |sequence, (index, row)| match row {
            Step::Show {
                hold: PictureHold::Timed(_),
                ..
            } => Some(sequence),
            &Step::Signal(signal) => {
                let following = StepIndex(index).next();
                let next = sequence.accept(signal, following)?;
                match rows.step(following) {
                    Some(Step::Show {
                        hold: PictureHold::Timed(_),
                        ..
                    }) => Some(next),
                    _ => None,
                }
            }
            Step::Show {
                hold: PictureHold::Settled,
                ..
            }
            | Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        },
    )?;
    match sequence {
        TakeoffSequence::Lifted(show) => Some(show),
        TakeoffSequence::BeforeFirstHop
        | TakeoffSequence::BeforeSecondHop
        | TakeoffSequence::BeforeLift => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RidleyPictureProgram {
    rows: Program<PictureFamily>,
    #[serde(skip)]
    lift_show: Option<StepIndex>,
}

struct HeldShow {
    index: StepIndex,
    show: RidleyPictureShow,
    runs: Option<u16>,
}

pub(super) struct PictureAdvance<T> {
    pub(super) picture: Option<RidleyPicture>,
    pub(super) effects: T,
}

impl RidleyPictureProgram {
    pub(super) fn is_before_lift(&self, progress: PictureProgress) -> bool {
        match (progress, self.lift_show) {
            (
                PictureProgress::Timed(Cursor {
                    at: At::On(step), ..
                }),
                Some(lift),
            ) => step < lift,
            _ => false,
        }
    }

    #[must_use]
    pub const fn rows(&self) -> &Program<PictureFamily> {
        &self.rows
    }

    #[must_use]
    pub fn showing(&self, progress: PictureProgress) -> Option<RidleyPictureShow> {
        self.held_show(progress).map(|held| held.show)
    }

    #[must_use]
    pub fn figure_runs(&self, progress: PictureProgress) -> Option<(usize, Option<u16>)> {
        let held = self.held_show(progress)?;
        let number = self
            .rows
            .steps()
            .iter()
            .take(held.index.next().0)
            .filter(|row| matches!(row, Step::Show { .. }))
            .count();
        Some((number, held.runs))
    }

    fn held_show(&self, progress: PictureProgress) -> Option<HeldShow> {
        let (index, remaining) = match progress {
            PictureProgress::Timed(Cursor {
                at: At::On(index),
                hold,
                counter: None,
            }) => (index, Some(hold)),
            PictureProgress::Settled => (StepIndex(self.rows.steps().len().checked_sub(1)?), None),
            PictureProgress::Timed(_) => return None,
        };
        let Step::Show { shows, hold } = self.rows.step(index)? else {
            return None;
        };
        let runs = match (*hold, remaining) {
            (PictureHold::Timed(authored), Some(runs_left)) => Some(
                authored
                    .get()
                    .checked_sub(runs_left.get())?
                    .saturating_add(1),
            ),
            (PictureHold::Settled, None) => None,
            (PictureHold::Timed(_), None) | (PictureHold::Settled, Some(_)) => return None,
        };
        Some(HeldShow {
            index,
            show: *shows,
            runs,
        })
    }

    fn progress_at(&self, after: Cursor) -> Option<PictureProgress> {
        let At::On(step) = after.at else {
            return None;
        };
        let Step::Show { hold, .. } = self.rows.step(step)? else {
            return None;
        };
        Some(match hold {
            PictureHold::Timed(_) => PictureProgress::Timed(after),
            PictureHold::Settled => PictureProgress::Settled,
        })
    }
}

pub(super) struct PictureSelection<'a> {
    kind: PictureProgramKind,
    program: &'a RidleyPictureProgram,
}

impl PictureSelection<'_> {
    const fn picture(&self, progress: PictureProgress) -> RidleyPicture {
        RidleyPicture {
            program: self.kind,
            progress,
        }
    }

    pub(super) fn start(&self) -> Option<RidleyPicture> {
        let ran = program::run(
            Cursor {
                at: At::Before(StepIndex(0)),
                hold: Frames::ONE,
                counter: None,
            },
            &self.program.rows,
            &mut PictureFamily,
        );
        self.program
            .progress_at(ran.after?)
            .map(|progress| self.picture(progress))
    }

    pub(super) fn advance<T>(
        &self,
        picture: Option<RidleyPicture>,
        effects: T,
        respond: impl FnMut(T, PictureSignal) -> T,
    ) -> Result<PictureAdvance<T>, T> {
        let Some(prior) = picture.filter(|candidate| candidate.program == self.kind) else {
            return Err(effects);
        };
        let progress = prior.progress;
        let PictureProgress::Timed(cursor) = progress else {
            return Ok(PictureAdvance {
                picture: Some(self.picture(progress)),
                effects,
            });
        };
        let ran = program::run(cursor, &self.program.rows, &mut PictureFamily);
        let Some(next) = ran.after.and_then(|after| self.program.progress_at(after)) else {
            return Ok(PictureAdvance {
                picture: None,
                effects,
            });
        };
        let signals = ran.handed.into_iter().filter_map(|event| match event {
            Event::Signal(row) => Some(*row),
            Event::Show { .. } | Event::Spawn(_) => None,
        });
        Ok(PictureAdvance {
            picture: Some(self.picture(next)),
            effects: signals.fold(effects, respond),
        })
    }
}
