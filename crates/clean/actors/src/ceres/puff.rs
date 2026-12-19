use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

const FIGURES: u16 = 7;
const FIGURE_HOLD: u16 = 3;
type FigureHold = Bounded<u8, 1, FIGURE_HOLD>;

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
pub struct Puff {
    figure: PuffFigure,
    remaining_hold: FigureHold,
}

impl Puff {
    pub(crate) const COMES: Self = Self {
        figure: PuffFigure::FIRST,
        remaining_hold: Bounded::HIGHEST,
    };

    #[must_use]
    pub const fn new(figure: PuffFigure, remaining_hold: u8) -> Option<Self> {
        match FigureHold::new(remaining_hold) {
            Some(remaining_hold) => Some(Self {
                figure,
                remaining_hold,
            }),
            None => None,
        }
    }

    #[must_use]
    pub const fn figure(self) -> PuffFigure {
        self.figure
    }

    #[must_use]
    pub const fn remaining_hold(self) -> u8 {
        self.remaining_hold.get()
    }

    pub(crate) const fn ran(self) -> Option<Self> {
        if let Some(remaining_hold) = self.remaining_hold.predecessor() {
            return Some(Self {
                remaining_hold,
                ..self
            });
        }
        match self.figure.next() {
            Some(figure) => Some(Self {
                figure,
                remaining_hold: Bounded::HIGHEST,
            }),
            None => None,
        }
    }
}
