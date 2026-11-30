const FIGURES: u8 = 7;
const FIGURE_HOLD: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VentFacing {
    Down,
    Left,
    Right,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PuffFigure(u8);

impl PuffFigure {
    pub const FIRST: Self = Self(1);

    #[must_use]
    pub const fn new(figure: u8) -> Option<Self> {
        if figure >= 1 && figure <= FIGURES {
            Some(Self(figure))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    const fn next(self) -> Option<Self> {
        Self::new(self.0.saturating_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Puff {
    figure: PuffFigure,
    remaining_hold: u8,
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
