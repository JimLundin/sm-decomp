use core::num::Wrapping;

use enum_map::{Array, Enum};
use types::{Pair, Px};

use crate::bosses::ridley::sequence::{FigureLength, ShownFigure};

const HOLD_LEFT: Px = Wrapping(16);
const HOLD_DOWN: Px = Wrapping(22);
const FIDGET_RUNS: u8 = 10;
const ODD_BIT: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize)]
pub enum BabyLook {
    First,
    Second,
    Third,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize)]
pub enum BabyColours {
    Glow1,
    Glow2,
    Glow3,
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BabyCry;

impl BabyCry {
    pub const QUEUE_LIMIT: u8 = 6;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum FidgetFigure {
    Zero,
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
}

impl FidgetFigure {
    const fn look(self) -> BabyLook {
        match self {
            Self::Zero | Self::Four => BabyLook::First,
            Self::One | Self::Three | Self::Five | Self::Seven => BabyLook::Second,
            Self::Two | Self::Six => BabyLook::Third,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum GlowFigure {
    Zero,
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Eleven,
}

struct GlowRow {
    look: BabyLook,
    runs: u8,
    colours: BabyColours,
}

impl GlowFigure {
    const fn row(self) -> GlowRow {
        match self {
            Self::Zero | Self::Eight => GlowRow {
                look: BabyLook::First,
                runs: 6,
                colours: BabyColours::Glow1,
            },
            Self::One | Self::Seven => GlowRow {
                look: BabyLook::Second,
                runs: 5,
                colours: BabyColours::Glow2,
            },
            Self::Two | Self::Six => GlowRow {
                look: BabyLook::Third,
                runs: 4,
                colours: BabyColours::Glow3,
            },
            Self::Three | Self::Five => GlowRow {
                look: BabyLook::Second,
                runs: 3,
                colours: BabyColours::Glow2,
            },
            Self::Four => GlowRow {
                look: BabyLook::First,
                runs: 2,
                colours: BabyColours::Glow1,
            },
            Self::Nine => GlowRow {
                look: BabyLook::Second,
                runs: 7,
                colours: BabyColours::Glow2,
            },
            Self::Ten => GlowRow {
                look: BabyLook::Third,
                runs: 8,
                colours: BabyColours::Glow3,
            },
            Self::Eleven => GlowRow {
                look: BabyLook::Second,
                runs: 9,
                colours: BabyColours::Glow2,
            },
        }
    }
}

fn following<F: Enum>(figure: F) -> Option<F> {
    figure
        .into_usize()
        .checked_add(1)
        .filter(|&next| next < <F::Array<()> as Array>::LENGTH)
        .map(F::from_usize)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BabyFigure {
    Fidget(FidgetFigure),
    Glow(GlowFigure),
}

impl BabyFigure {
    #[must_use]
    pub const fn look(self) -> BabyLook {
        match self {
            Self::Fidget(figure) => figure.look(),
            Self::Glow(figure) => figure.row().look,
        }
    }

    fn after(self, random: u16) -> BabyTurn {
        match self {
            Self::Fidget(figure) => Self::after_fidget(figure, random),
            Self::Glow(figure) => Self::after_glow(figure),
        }
    }

    fn after_fidget(figure: FidgetFigure, random: u16) -> BabyTurn {
        let Some(next) = following(figure) else {
            return fidget_over(random);
        };
        BabyTurn::quiet(Self::Fidget(next))
    }

    fn after_glow(figure: GlowFigure) -> BabyTurn {
        let Some(next) = following(figure) else {
            return BabyTurn {
                routine: BabyRoutine::starting(Self::Fidget(FidgetFigure::Zero)),
                cry: None,
                colours: Some(BabyColours::Rest),
            };
        };
        BabyTurn::glowing(next)
    }
}

impl FigureLength for BabyFigure {
    fn length(self) -> u8 {
        match self {
            Self::Fidget(_) => FIDGET_RUNS,
            Self::Glow(figure) => figure.row().runs,
        }
    }
}

const fn fidget_over(random: u16) -> BabyTurn {
    if random & ODD_BIT == ODD_BIT {
        BabyTurn::quiet(BabyFigure::Fidget(FidgetFigure::Zero))
    } else {
        BabyTurn {
            cry: Some(BabyCry),
            ..BabyTurn::glowing(GlowFigure::Zero)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BabyRoutine {
    New,
    Showing(ShownFigure<BabyFigure>),
}

impl BabyRoutine {
    const fn starting(figure: BabyFigure) -> Self {
        Self::Showing(ShownFigure::first_run(figure))
    }

    #[must_use]
    pub const fn look(self) -> Option<BabyLook> {
        match self {
            Self::New => None,
            Self::Showing(shown) => Some(shown.figure().look()),
        }
    }

    fn run(self, random: u16) -> BabyTurn {
        let Self::Showing(shown) = self else {
            return BabyTurn::quiet(BabyFigure::Fidget(FidgetFigure::Zero));
        };
        let Some(advanced) = shown.one_run_more() else {
            return shown.figure().after(random);
        };
        BabyTurn {
            routine: Self::Showing(advanced),
            cry: None,
            colours: None,
        }
    }
}

struct BabyTurn {
    routine: BabyRoutine,
    cry: Option<BabyCry>,
    colours: Option<BabyColours>,
}

impl BabyTurn {
    const fn quiet(figure: BabyFigure) -> Self {
        Self {
            routine: BabyRoutine::starting(figure),
            cry: None,
            colours: None,
        }
    }

    const fn glowing(figure: GlowFigure) -> Self {
        Self {
            routine: BabyRoutine::starting(BabyFigure::Glow(figure)),
            cry: None,
            colours: Some(figure.row().colours),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Baby {
    pub routine: BabyRoutine,
    pub position: Option<Pair<Px>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BabyRun {
    pub baby: Baby,
    pub cry: Option<BabyCry>,
    pub colours: Option<BabyColours>,
}

impl Baby {
    pub const NEW: Self = Self {
        routine: BabyRoutine::New,
        position: None,
    };

    #[must_use]
    pub fn run(self, ridley: Pair<Px>, random: u16) -> BabyRun {
        let turn = self.routine.run(random);
        BabyRun {
            baby: Self {
                routine: turn.routine,
                position: Some(Pair {
                    x: ridley.x - HOLD_LEFT,
                    y: ridley.y + HOLD_DOWN,
                }),
            },
            cry: turn.cry,
            colours: turn.colours,
        }
    }
}
