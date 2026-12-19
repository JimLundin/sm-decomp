use types::Side;

use crate::door::phase::{Phase, Quarter};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FigureLook {
    Closed,
    Ajar1,
    Ajar2,
    Ajar3,
    Open,
    Side,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figure {
    pub look: FigureLook,
    pub facing: Side,
}

pub(super) struct Figures {
    left: Option<Figure>,
    right: Option<Figure>,
}

impl Figures {
    const NONE: Self = Self {
        left: None,
        right: None,
    };

    const fn facing_its_way(look: FigureLook) -> Self {
        Self {
            left: Some(Figure {
                look,
                facing: Side::Left,
            }),
            right: Some(Figure {
                look,
                facing: Side::Right,
            }),
        }
    }

    const fn always(look: FigureLook, facing: Side) -> Self {
        let figure = Some(Figure { look, facing });
        Self {
            left: figure,
            right: figure,
        }
    }

    pub(super) const fn for_door(self, facing: Side) -> Option<Figure> {
        match facing {
            Side::Left => self.left,
            Side::Right => self.right,
        }
    }
}

const OPEN_DOOR: Figures = Figures {
    left: Some(Figure {
        look: FigureLook::Closed,
        facing: Side::Left,
    }),
    right: Some(Figure {
        look: FigureLook::Open,
        facing: Side::Right,
    }),
};

#[must_use]
pub(super) const fn figures(phase: Phase) -> Figures {
    match phase {
        Phase::Placed { .. } => Figures::NONE,
        Phase::Starting { .. } => Figures::always(FigureLook::Closed, Side::Right),
        Phase::Closed { .. } | Phase::Slammed { .. } | Phase::Locked { .. } => {
            Figures::facing_its_way(FigureLook::Closed)
        }
        Phase::Opening {
            quarter: Quarter::First,
            ..
        }
        | Phase::Closing {
            quarter: Quarter::Fourth,
            ..
        }
        | Phase::Slamming {
            quarter: Quarter::Fourth,
            ..
        } => Figures::facing_its_way(FigureLook::Ajar1),
        Phase::Opening {
            quarter: Quarter::Second,
            ..
        }
        | Phase::Closing {
            quarter: Quarter::Third,
            ..
        }
        | Phase::Slamming {
            quarter: Quarter::Third,
            ..
        } => Figures::facing_its_way(FigureLook::Ajar2),
        Phase::Opening {
            quarter: Quarter::Third,
            ..
        }
        | Phase::Closing {
            quarter: Quarter::Second,
            ..
        }
        | Phase::Slamming {
            quarter: Quarter::Second,
            ..
        } => Figures::facing_its_way(FigureLook::Ajar3),
        Phase::Opening {
            quarter: Quarter::Fourth,
            ..
        }
        | Phase::Closing {
            quarter: Quarter::First,
            ..
        }
        | Phase::Slamming {
            quarter: Quarter::First,
            ..
        }
        | Phase::Lingering { .. } => Figures::facing_its_way(FigureLook::Open),
        Phase::Open { .. } => OPEN_DOOR,
        Phase::Wall { .. } => Figures::always(FigureLook::Closed, Side::Left),
        Phase::Standing { .. } | Phase::Unseen { .. } => Figures::facing_its_way(FigureLook::Side),
    }
}
