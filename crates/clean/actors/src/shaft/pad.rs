pub mod wait;

use core::num::Wrapping;

use types::{Fixed, Pair, Parts, Px};

use crate::population::rules::Rules;
use crate::shaft::look::AlternatingLook;
use crate::shaft::pad::wait::PadWait;

const PAD_BELOW_HER: Px = Wrapping(28);
const COVER_Y: Px = Wrapping(97);
const ONE_PIXEL: Px = Wrapping(1);

const fn flickered(look: Option<AlternatingLook>) -> AlternatingLook {
    match look {
        Some(look) => look.other(),
        None => AlternatingLook::First,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pad {
    pub wait: PadWait,
    pub position: Pair<Px>,
    pub look: Option<AlternatingLook>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadFigure {
    pub look: AlternatingLook,
    pub position: Pair<Px>,
}

struct PadRun {
    pad: Option<Pad>,
    her_y: Px,
}

impl Pad {
    fn place(her: Pair<Px>, wait: PadWait) -> Self {
        Self {
            wait,
            position: Pair {
                x: her.x,
                y: her.y + PAD_BELOW_HER,
            },
            look: None,
        }
    }

    fn run(self, her_y: Px, floor: Px) -> PadRun {
        let look = Some(flickered(self.look));
        if let Some(wait) = self.wait.counted_down() {
            return PadRun {
                pad: Some(Self { wait, look, ..self }),
                her_y,
            };
        }
        if !above_floor(her_y, floor) {
            return PadRun {
                pad: None,
                her_y: floor,
            };
        }
        PadRun {
            pad: Some(Self {
                wait: PadWait::OVER,
                position: Pair {
                    x: self.position.x,
                    y: her_y + PAD_BELOW_HER,
                },
                look,
            }),
            her_y: her_y + ONE_PIXEL,
        }
    }

    fn figure(self) -> Option<PadFigure> {
        self.look.map(|look| PadFigure {
            look,
            position: self.position,
        })
    }
}

const fn above_floor(her_y: Px, floor: Px) -> bool {
    her_y.0.wrapping_sub(floor.0).cast_signed() < 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Cover {
    pub position: Pair<Px>,
}

impl Cover {
    const fn place(her: Pair<Px>) -> Self {
        Self {
            position: Pair {
                x: her.x,
                y: COVER_Y,
            },
        }
    }

    fn run(self, her_y: Px, floor: Px) -> Option<Self> {
        if her_y == floor {
            return None;
        }
        Some(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PadAndCover {
    pub pad: Option<Pad>,
    pub cover: Option<Cover>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadAndCoverFigures {
    pub pad: Option<PadFigure>,
    pub cover: Option<Pair<Px>>,
}

impl PadAndCoverFigures {
    const NONE: Self = Self {
        pad: None,
        cover: None,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadAndCoverStep {
    pub pad_and_cover: PadAndCover,
    pub her_y: Fixed,
    pub figures: PadAndCoverFigures,
}

impl PadAndCover {
    #[must_use]
    pub fn arrival(her: Pair<Px>, rules: &Rules) -> PadAndCoverStep {
        PadAndCoverStep {
            pad_and_cover: Self {
                pad: Some(Pad::place(her, rules.pad_wait)),
                cover: Some(Cover::place(her)),
            },
            her_y: types::px(her.y),
            figures: PadAndCoverFigures::NONE,
        }
    }

    #[must_use]
    pub fn run(self, her_height: Fixed, rules: &Rules) -> PadAndCoverStep {
        let mut her_y = her_height.pixel();
        let carried = self.pad.map(|pad| pad.run(her_y, rules.floor));
        if let Some(run) = &carried {
            her_y = run.her_y;
        }
        let pad_and_cover = Self {
            pad: carried.and_then(|run| run.pad),
            cover: self.cover.and_then(|cover| cover.run(her_y, rules.floor)),
        };
        PadAndCoverStep {
            pad_and_cover,
            her_y: types::fixed(her_y, her_height.sub()),
            figures: PadAndCoverFigures {
                pad: pad_and_cover.pad.and_then(Pad::figure),
                cover: pad_and_cover.cover.map(|cover| cover.position),
            },
        }
    }

    #[must_use]
    pub const fn holds_her(&self) -> bool {
        self.pad.is_some()
    }
}
