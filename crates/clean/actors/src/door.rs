pub mod figure;
pub(crate) mod kind;
pub mod phase;

use collision::DoorContact;
use serde::{Deserialize, Serialize};
use types::{Hitbox, Pair, Px, Side};

use crate::bosses::ridley::outcome::RidleyOutcome;
use crate::door::figure::{Figure, figures};
use crate::door::phase::{Phase, Quarter, Wait};
use crate::population::inputs::Inputs;
use crate::population::rules::Rules;
use crate::population::stage::{
    DoorColours, DoorOwner, ShakeLayers, ShakeMotion, ShakeStart, Stage,
};

pub use kind::{DoorKind, REFERENCE_DOOR_RADIUS};

const PAUSE_FRAMES: u16 = 2;
const PAUSE: Wait = Wait::new(PAUSE_FRAMES).expect("the pause is 2 frames, not 0");
const LOCK_LOOK_FRAMES: u16 = 2;
const LOCK_LOOK: Wait = Wait::new(LOCK_LOOK_FRAMES).expect("the lock's look is 2 frames, not 0");

impl DoorKind {
    const fn first_phase(self, stage: Stage, rules: &Rules) -> Phase {
        match self {
            Self::ShaftDoor if stage.ridley_has_fled() => Phase::Wall { wait: Wait::ONE },
            Self::Door | Self::ShaftDoor => Phase::Starting { wait: rules.poll },
            Self::RidleyDoor => Phase::Lingering { wait: PAUSE },
            Self::GetawayWall => getaway_wall(stage),
        }
    }

    const fn shake_layers(self) -> Option<ShakeLayers> {
        match self {
            Self::Door | Self::ShaftDoor => Some(ShakeLayers::Whole),
            Self::RidleyDoor => Some(ShakeLayers::Back),
            Self::GetawayWall => None,
        }
    }

    const fn colours_over(self, stage: Stage) -> DoorOwner {
        if matches!((self, stage), (Self::RidleyDoor, Stage::Calm)) {
            DoorOwner::HisDoor
        } else {
            DoorOwner::Doors
        }
    }
}

const fn getaway_wall(stage: Stage) -> Phase {
    match stage {
        Stage::Getaway => Phase::Standing { wait: Wait::ONE },
        Stage::Calm | Stage::Escape => Phase::Unseen { wait: Wait::ONE },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CeresDoor {
    pub kind: DoorKind,
    pub facing: Side,
    pub position: Pair<Px>,
    pub phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub door: CeresDoor,
    pub colours: DoorColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpeningSound;

impl OpeningSound {
    pub const QUEUE_LIMIT: u8 = 6;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub door: CeresDoor,
    pub sound: Option<OpeningSound>,
    pub shake: Option<ShakeStart>,
}

impl CeresDoor {
    #[must_use]
    pub const fn place(
        kind: DoorKind,
        facing: Side,
        position: Pair<Px>,
        stage: Stage,
    ) -> Placement {
        let door = Self {
            kind,
            facing,
            position,
            phase: Phase::Placed { wait: Wait::ONE },
        };
        Placement {
            door,
            colours: door.colours(stage),
        }
    }

    #[must_use]
    pub const fn colours(self, stage: Stage) -> DoorColours {
        DoorColours {
            colours: stage.door_colours(),
            over: self.kind.colours_over(stage),
        }
    }

    #[must_use]
    pub fn run(self, inputs: &Inputs, rules: &Rules) -> Run {
        let counted = self.phase.counted_down();
        let phase = self.count_or_step(counted, inputs, rules);
        let sound = if counted.is_none()
            && matches!(
                phase,
                Phase::Opening {
                    quarter: Quarter::First,
                    ..
                }
            ) {
            Some(OpeningSound)
        } else {
            None
        };
        Run {
            door: Self { phase, ..self },
            sound,
            shake: self.kind.shake_layers().and_then(|layers| {
                inputs.escape_shake(rules).map(|shake| ShakeStart {
                    shake,
                    layers,
                    motion: ShakeMotion::Diagonal,
                })
            }),
        }
    }

    const fn count_or_step(self, counted: Option<Phase>, inputs: &Inputs, rules: &Rules) -> Phase {
        let Some(phase) = counted else {
            return self.step(inputs, rules);
        };
        phase
    }

    const fn step(self, inputs: &Inputs, rules: &Rules) -> Phase {
        let near = inputs.she_is_near(self.position, rules.reach);
        match (self.phase, near) {
            (Phase::Placed { .. }, _) => self.kind.first_phase(inputs.stage, rules),
            (Phase::Starting { .. } | Phase::Open { .. }, true) => Phase::Open { wait: rules.poll },
            (Phase::Starting { .. } | Phase::Closed { .. }, false) => {
                Phase::Closed { wait: rules.poll }
            }
            (Phase::Closed { .. }, true) => Phase::Opening {
                quarter: Quarter::First,
                wait: rules.hold,
            },
            (Phase::Open { .. }, false) => Phase::Closing {
                quarter: Quarter::First,
                wait: rules.hold,
            },
            (Phase::Opening { quarter, .. }, _) => next_opening(quarter, rules),
            (Phase::Closing { quarter, .. }, _) => next_closing(quarter, rules),
            (Phase::Wall { .. }, _) => Phase::Wall { wait: Wait::ONE },
            (Phase::Lingering { .. }, _) => Phase::Slamming {
                quarter: Quarter::First,
                wait: rules.slam,
            },
            (Phase::Slamming { quarter, .. }, _) => next_slamming(quarter, rules),
            (Phase::Locked { .. }, _) if matches!(inputs.ridley, RidleyOutcome::Defeated) => {
                Phase::Closed { wait: rules.poll }
            }
            (Phase::Locked { .. } | Phase::Slammed { .. }, _) => Phase::Locked { wait: LOCK_LOOK },
            (Phase::Standing { .. } | Phase::Unseen { .. }, _) => getaway_wall(inputs.stage),
        }
    }

    #[must_use]
    pub const fn position_beside_ridley(self) -> Option<Pair<Px>> {
        if self.phase.drawn_with_ridley() {
            Some(self.position)
        } else {
            None
        }
    }

    #[must_use]
    pub const fn figure(self) -> Option<Figure> {
        figures(self.phase).for_door(self.facing)
    }

    #[must_use]
    pub fn shot_contact(self, rules: &Rules) -> DoorContact {
        let Some(hitbox) = self.contact_box(rules) else {
            return DoorContact::Passable;
        };
        DoorContact::Box(hitbox)
    }

    #[must_use]
    pub fn blocking(self, rules: &Rules) -> Option<Hitbox> {
        if matches!(self.kind, DoorKind::GetawayWall) {
            return None;
        }
        self.contact_box(rules)
    }

    fn contact_box(self, rules: &Rules) -> Option<Hitbox> {
        if self.phase.solid() {
            Some(Hitbox {
                centre: self.position,
                radius: rules.door_radii[self.kind],
            })
        } else {
            None
        }
    }
}

const fn next_opening(quarter: Quarter, rules: &Rules) -> Phase {
    let Some(quarter) = quarter.next() else {
        return Phase::Open { wait: rules.poll };
    };
    Phase::Opening {
        quarter,
        wait: rules.hold,
    }
}

const fn next_closing(quarter: Quarter, rules: &Rules) -> Phase {
    let Some(quarter) = quarter.next() else {
        return Phase::Closed { wait: rules.poll };
    };
    Phase::Closing {
        quarter,
        wait: rules.hold,
    }
}

const fn next_slamming(quarter: Quarter, rules: &Rules) -> Phase {
    let Some(quarter) = quarter.next() else {
        return Phase::Slammed { wait: Wait::ONE };
    };
    Phase::Slamming {
        quarter,
        wait: rules.slam,
    }
}
