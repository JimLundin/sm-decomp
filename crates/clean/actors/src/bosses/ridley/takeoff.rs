use core::num::Wrapping;

use types::{Pair, Px};

use crate::bosses::ridley::flight::Speed;
use crate::bosses::ridley::roar::RidleyLook;
use crate::bosses::ridley::sequence::{FigureLength, FigureSequence, NextFigure};

pub(super) const LIFT_OFF: Pair<Speed> = Pair {
    x: Wrapping(0),
    y: Wrapping(-352),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TimedTakeOffFigure {
    First,
    Second,
    Third,
    Fourth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TakeOffStart {
    Hop(Pair<i16>),
    LiftOff,
}

struct TakeOffRow {
    look: RidleyLook,
    runs: u8,
    start: Option<TakeOffStart>,
}

impl TimedTakeOffFigure {
    const fn row(self) -> TakeOffRow {
        match self {
            Self::First => TakeOffRow {
                look: RidleyLook::Rest,
                runs: 3,
                start: None,
            },
            Self::Second => TakeOffRow {
                look: RidleyLook::TakeOff1,
                runs: 4,
                start: Some(TakeOffStart::Hop(Pair { x: 1, y: -12 })),
            },
            Self::Third => TakeOffRow {
                look: RidleyLook::TakeOff2,
                runs: 5,
                start: Some(TakeOffStart::Hop(Pair { x: -4, y: -8 })),
            },
            Self::Fourth => TakeOffRow {
                look: RidleyLook::TakeOff1,
                runs: 17,
                start: Some(TakeOffStart::LiftOff),
            },
        }
    }
}

impl FigureLength for TimedTakeOffFigure {
    fn length(self) -> u8 {
        self.row().runs
    }
}

impl NextFigure for TimedTakeOffFigure {
    fn next(self) -> Option<Self> {
        match self {
            Self::First => Some(Self::Second),
            Self::Second => Some(Self::Third),
            Self::Third => Some(Self::Fourth),
            Self::Fourth => None,
        }
    }
}

pub type TakeOffFigure = FigureSequence<TimedTakeOffFigure>;

impl TakeOffFigure {
    pub const START: Self = Self::starting(TimedTakeOffFigure::First);

    #[must_use]
    pub const fn look(self) -> RidleyLook {
        match self {
            Self::Timed(shown) => shown.figure().row().look,
            Self::Fifth => RidleyLook::Rest,
        }
    }

    pub(super) const fn starts(self) -> Option<TakeOffStart> {
        match self {
            Self::Timed(shown) if shown.runs() == 1 => shown.figure().row().start,
            Self::Timed(_) | Self::Fifth => None,
        }
    }
}

pub(super) const fn hopped(position: Pair<Px>, hop: Pair<i16>) -> Pair<Px> {
    Pair {
        x: Wrapping(position.x.0.wrapping_add_signed(hop.x)),
        y: Wrapping(position.y.0.wrapping_add_signed(hop.y)),
    }
}
