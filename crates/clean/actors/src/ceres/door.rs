use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use types::{Hitbox, Pair, Px, Radius, Side};

use crate::ceres::figure::{Figure, figures};
use crate::ceres::inputs::Inputs;
use crate::ceres::phase::{Phase, Quarter, Wait};
use crate::ceres::rules::Rules;
use crate::ceres::station::{
    DoorColours, DoorPalette, ShakeLayers, ShakeMotion, ShakeStart, Stage,
};

pub const BOX_RADIUS: Radius = Pair {
    x: Wrapping(8),
    y: Wrapping(32),
};

const PAUSE_FRAMES: u16 = 2;
const PAUSE: Wait = Wait::new(PAUSE_FRAMES).expect("the pause is 2 frames, not 0");
const LOCK_LOOK_FRAMES: u16 = 2;
const LOCK_LOOK: Wait = Wait::new(LOCK_LOOK_FRAMES).expect("the lock's look is 2 frames, not 0");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorKind {
    Door,
    GetawayWall,
    RidleyDoor,
    ShaftDoor,
}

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

    const fn palette(self, stage: Stage) -> DoorPalette {
        if matches!((self, stage), (Self::RidleyDoor, Stage::Calm)) {
            DoorPalette::Own
        } else {
            DoorPalette::Doors
        }
    }
}

const fn getaway_wall(stage: Stage) -> Phase {
    match stage {
        Stage::Getaway => Phase::Standing { wait: Wait::ONE },
        Stage::Calm | Stage::Escape => Phase::Unseen { wait: Wait::ONE },
    }
}

const fn lock(ridley_beaten: bool, rules: &Rules) -> Phase {
    if ridley_beaten {
        Phase::Closed { wait: rules.poll }
    } else {
        Phase::Locked { wait: LOCK_LOOK }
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
            set: stage.door_colours(),
            palette: self.kind.palette(stage),
        }
    }

    #[must_use]
    pub fn run(self, inputs: &Inputs, rules: &Rules) -> Run {
        let counted = self.phase.counted_down();
        let phase = counted.unwrap_or_else(|| self.step(inputs, rules));
        let opening_starts = matches!(
            phase,
            Phase::Opening {
                quarter: Quarter::First,
                ..
            }
        );
        Run {
            door: Self { phase, ..self },
            sound: (counted.is_none() && opening_starts).then_some(OpeningSound),
            shake: self.kind.shake_layers().and_then(|layers| {
                inputs.escape_shake(rules).map(|shake| ShakeStart {
                    shake,
                    layers,
                    motion: ShakeMotion::Diagonal,
                })
            }),
        }
    }

    fn step(self, inputs: &Inputs, rules: &Rules) -> Phase {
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
            (Phase::Opening { quarter, .. }, _) => {
                quarter
                    .next()
                    .map_or(Phase::Open { wait: rules.poll }, |quarter| Phase::Opening {
                        quarter,
                        wait: rules.hold,
                    })
            }
            (Phase::Closing { quarter, .. }, _) => {
                quarter
                    .next()
                    .map_or(Phase::Closed { wait: rules.poll }, |quarter| {
                        Phase::Closing {
                            quarter,
                            wait: rules.hold,
                        }
                    })
            }
            (Phase::Wall { .. }, _) => Phase::Wall { wait: Wait::ONE },
            (Phase::Lingering { .. }, _) => Phase::Slamming {
                quarter: Quarter::First,
                wait: rules.slam,
            },
            (Phase::Slamming { quarter, .. }, _) => {
                quarter
                    .next()
                    .map_or(Phase::Slammed { wait: Wait::ONE }, |quarter| {
                        Phase::Slamming {
                            quarter,
                            wait: rules.slam,
                        }
                    })
            }
            (Phase::Slammed { .. }, _) => Phase::Locked { wait: LOCK_LOOK },
            (Phase::Locked { .. }, _) => lock(inputs.ridley_beaten, rules),
            (Phase::Standing { .. } | Phase::Unseen { .. }, _) => getaway_wall(inputs.stage),
        }
    }

    #[must_use]
    pub const fn figure(self) -> Option<Figure> {
        figures(self.phase).for_door(self.facing)
    }

    #[must_use]
    pub const fn hitbox(self) -> Hitbox {
        Hitbox {
            centre: self.position,
            radius: BOX_RADIUS,
        }
    }
}
