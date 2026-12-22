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
    #[must_use]
    pub fn new(roar: Program<PictureFamily>, takeoff: Program<PictureFamily>) -> Option<Self> {
        if !admits_roar(&roar) {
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

fn admits_roar(rows: &Program<PictureFamily>) -> bool {
    matches!(
        rows.0.as_slice(),
        [
            waiting,
            Step::Signal(PictureSignal::Roar),
            opening,
            later @ ..,
            Step::Show {
                hold: PictureHold::Settled,
                shows: RidleyPictureShow { roaring: RoarPresence::Quiet, .. },
            },
        ] if timed_voice(waiting, RoarPresence::Quiet)
            && timed_voice(opening, RoarPresence::Voiced)
            && later.iter().all(|row| timed_voice(row, RoarPresence::Voiced))
    )
}

fn timed_voice(row: &Step<PictureFamily>, presence: RoarPresence) -> bool {
    matches!(row, Step::Show { shows, hold: PictureHold::Timed(_) } if shows.roaring == presence)
}

fn lift_show(rows: &Program<PictureFamily>) -> Option<StepIndex> {
    const HOPS: usize = 2;

    let [
        Step::Show {
            hold: PictureHold::Timed(_),
            ..
        },
        ..,
    ] = rows.0.as_slice()
    else {
        return None;
    };
    let mut hops = 0_usize;
    let mut lift = None;
    for (index, row) in rows.0.iter().enumerate().skip(1) {
        let show = StepIndex(index).next();
        let enters_timed_show = matches!(
            rows.0.get(show.0),
            Some(Step::Show {
                hold: PictureHold::Timed(_),
                ..
            })
        );
        match row {
            Step::Show {
                hold: PictureHold::Timed(_),
                ..
            } => (),
            Step::Show {
                hold: PictureHold::Settled,
                ..
            } if show.0 == rows.0.len() => {
                return lift;
            }
            Step::Signal(PictureSignal::Hop(_)) if hops < HOPS && enters_timed_show => {
                hops = hops.saturating_add(1);
            }
            Step::Signal(PictureSignal::Lift(_))
                if hops == HOPS && lift.is_none() && enters_timed_show =>
            {
                lift = Some(show);
            }
            Step::Show { .. }
            | Step::Signal(_)
            | Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => return None,
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RidleyPictureProgram {
    rows: Program<PictureFamily>,
    #[serde(skip)]
    lift_show: Option<StepIndex>,
}

impl RidleyPictureProgram {
    pub(super) fn before_lift(&self, progress: PictureProgress) -> bool {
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
        self.held_show(progress).map(|(_, show, _)| show)
    }

    #[must_use]
    pub fn figure_runs(&self, progress: PictureProgress) -> Option<(usize, Option<u16>)> {
        let (step, _, runs) = self.held_show(progress)?;
        let number = self.shows().take_while(|(index, _)| *index <= step).count();
        Some((number, runs))
    }

    #[must_use]
    pub fn progress_at_figure(&self, number: usize, runs: Option<u16>) -> Option<PictureProgress> {
        let (index, hold) = self.shows().nth(number.checked_sub(1)?)?;
        match (hold, runs) {
            (PictureHold::Timed(authored), Some(elapsed)) => {
                let frames_left =
                    Frames::new(authored.get().checked_sub(elapsed.checked_sub(1)?)?)?;
                Some(PictureProgress::Timed(Cursor {
                    at: At::On(index),
                    hold: frames_left,
                    counter: None,
                }))
            }
            (PictureHold::Settled, None) => Some(PictureProgress::Settled),
            (PictureHold::Timed(_), None) | (PictureHold::Settled, Some(_)) => None,
        }
    }

    fn shows(&self) -> impl Iterator<Item = (StepIndex, PictureHold)> {
        self.rows
            .0
            .iter()
            .enumerate()
            .filter_map(|(index, row)| match row {
                Step::Show { hold, .. } => Some((StepIndex(index), *hold)),
                Step::Goto(_)
                | Step::Repeat { .. }
                | Step::Signal(_)
                | Step::Spawn(_)
                | Step::Family(_)
                | Step::End => None,
            })
    }

    fn held_show(
        &self,
        progress: PictureProgress,
    ) -> Option<(StepIndex, RidleyPictureShow, Option<u16>)> {
        let (index, remaining) = match progress {
            PictureProgress::Timed(Cursor {
                at: At::On(index),
                hold,
                counter: None,
            }) => (index, Some(hold)),
            PictureProgress::Settled => (StepIndex(self.rows.0.len().checked_sub(1)?), None),
            PictureProgress::Timed(_) => return None,
        };
        let Step::Show { shows, hold } = self.rows.0.get(index.0)? else {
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
        Some((index, *shows, runs))
    }

    pub(super) fn start(&self) -> Option<PictureProgress> {
        self.walk(
            Cursor {
                at: At::Before(StepIndex(0)),
                hold: Frames::ONE,
                counter: None,
            },
            |_| {},
        )
    }

    pub(super) fn advance(
        &self,
        progress: PictureProgress,
        signal: impl FnMut(PictureSignal),
    ) -> Option<PictureProgress> {
        match progress {
            PictureProgress::Timed(cursor) => self.walk(cursor, signal),
            PictureProgress::Settled => Some(progress),
        }
    }

    fn walk(
        &self,
        cursor: Cursor,
        mut signal: impl FnMut(PictureSignal),
    ) -> Option<PictureProgress> {
        let ran = program::run(cursor, &self.rows, &mut PictureFamily);
        let after = ran.after?;
        let At::On(step) = after.at else {
            return None;
        };
        let Step::Show { hold, .. } = self.rows.0.get(step.0)? else {
            return None;
        };
        let signals = ran.handed.into_iter().filter_map(|event| match event {
            Event::Signal(row) => Some(*row),
            Event::Show { .. } | Event::Spawn(_) => None,
        });
        for row in signals {
            signal(row);
        }
        Some(match hold {
            PictureHold::Timed(_) => PictureProgress::Timed(after),
            PictureHold::Settled => PictureProgress::Settled,
        })
    }
}
