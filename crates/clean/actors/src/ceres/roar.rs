use enum_map::Enum;

use crate::ceres::shown::{FigureLength, FigureSequence, NextFigure};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum RidleyLook {
    Rest,
    Open,
    Wide,
    TakeOff1,
    TakeOff2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimedRoarFigure {
    First,
    Second,
    Third,
    Fourth,
}

struct RoarRow {
    look: RidleyLook,
    runs: u8,
    roaring: bool,
}

impl TimedRoarFigure {
    const fn row(self) -> RoarRow {
        match self {
            Self::First => RoarRow {
                look: RidleyLook::Rest,
                runs: 6,
                roaring: false,
            },
            Self::Second | Self::Fourth => RoarRow {
                look: RidleyLook::Open,
                runs: 8,
                roaring: true,
            },
            Self::Third => RoarRow {
                look: RidleyLook::Wide,
                runs: 96,
                roaring: true,
            },
        }
    }
}

impl FigureLength for TimedRoarFigure {
    fn length(self) -> u8 {
        self.row().runs
    }
}

impl NextFigure for TimedRoarFigure {
    fn next(self) -> Option<Self> {
        match self {
            Self::First => Some(Self::Second),
            Self::Second => Some(Self::Third),
            Self::Third => Some(Self::Fourth),
            Self::Fourth => None,
        }
    }
}

pub type RoarFigure = FigureSequence<TimedRoarFigure>;

const ROAR_HEARD: RoarFigure = RoarFigure::starting(TimedRoarFigure::Second);

impl RoarFigure {
    pub const START: Self = Self::starting(TimedRoarFigure::First);

    #[must_use]
    pub const fn look(self) -> RidleyLook {
        match self {
            Self::Timed(shown) => shown.figure().row().look,
            Self::Fifth => RidleyLook::Rest,
        }
    }

    #[must_use]
    pub const fn roaring(self) -> bool {
        match self {
            Self::Timed(shown) => shown.figure().row().roaring,
            Self::Fifth => false,
        }
    }

    #[must_use]
    pub fn heard(self) -> bool {
        self == ROAR_HEARD
    }
}
