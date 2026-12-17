use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

const FIGURES: u16 = 7;
const FIGURE_HOLD: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VentFacing {
    Down,
    Left,
    Right,
    Up,
}

bounded_quantity! {
    pub struct PuffFigure(Bounded<u8, 1, FIGURES>) as u8;
}

impl PuffFigure {
    pub const FIRST: Self = Self(Bounded::LOWEST);

    const fn next(self) -> Option<Self> {
        Self::new(self.get().saturating_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "StoredPuff")]
pub struct Puff {
    figure: PuffFigure,
    remaining_hold: u8,
}

#[derive(Deserialize)]
struct StoredPuff {
    figure: PuffFigure,
    remaining_hold: u8,
}

impl TryFrom<StoredPuff> for Puff {
    type Error = &'static str;

    fn try_from(saved: StoredPuff) -> Result<Self, Self::Error> {
        Self::new(saved.figure, saved.remaining_hold).ok_or("invalid puff hold")
    }
}

impl Puff {
    pub(crate) const COMES: Self = Self {
        figure: PuffFigure::FIRST,
        remaining_hold: FIGURE_HOLD,
    };

    #[must_use]
    pub const fn new(figure: PuffFigure, remaining_hold: u8) -> Option<Self> {
        if remaining_hold >= 1 && remaining_hold <= FIGURE_HOLD {
            Some(Self {
                figure,
                remaining_hold,
            })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn figure(self) -> PuffFigure {
        self.figure
    }

    #[must_use]
    pub const fn remaining_hold(self) -> u8 {
        self.remaining_hold
    }

    pub(crate) const fn ran(self) -> Option<Self> {
        let remaining_hold = self.remaining_hold.saturating_sub(1);
        if remaining_hold >= 1 {
            return Some(Self {
                remaining_hold,
                ..self
            });
        }
        match self.figure.next() {
            Some(figure) => Some(Self {
                figure,
                remaining_hold: FIGURE_HOLD,
            }),
            None => None,
        }
    }
}
