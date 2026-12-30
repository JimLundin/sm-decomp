pub mod figure;
pub(crate) mod kind;
pub mod phase;
mod program;

use collision::DoorContact;
use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOffer};
use types::program::{At, Cursor, Frames};
use types::{Hitbox, Pair, Px, Side};

use crate::door::figure::Figure;
use crate::door::program::DoorTurn;
use crate::population::inputs::Inputs;
use crate::population::rules::Rules;
use crate::population::stage::{
    DoorColours, DoorOwner, ShakeLayers, ShakeMotion, ShakeStart, Stage,
};

pub use kind::{DoorKind, DoorVariant, REFERENCE_DOOR_RADIUS};
pub use program::{
    DoorChoice, DoorCondition, DoorFamily, DoorHold, DoorProgram, DoorShow, DoorSignal,
    Presentation, RidleyDraw, Solidity, Visibility,
};

#[derive(PartialEq, Eq)]
enum ContactParticipation {
    Included,
    Excluded,
}

struct DoorPolicy {
    projectiles: ContactParticipation,
    movement: ContactParticipation,
    shake_layers: Option<ShakeLayers>,
    calm_colours: DoorOwner,
}

impl DoorKind {
    const fn policy(self) -> DoorPolicy {
        match self {
            Self::Door | Self::ShaftDoor => DoorPolicy {
                projectiles: ContactParticipation::Included,
                movement: ContactParticipation::Included,
                shake_layers: Some(ShakeLayers::Whole),
                calm_colours: DoorOwner::Doors,
            },
            Self::RidleyDoor => DoorPolicy {
                projectiles: ContactParticipation::Excluded,
                movement: ContactParticipation::Included,
                shake_layers: Some(ShakeLayers::Back),
                calm_colours: DoorOwner::HisDoor,
            },
            Self::GetawayWall => DoorPolicy {
                projectiles: ContactParticipation::Excluded,
                movement: ContactParticipation::Excluded,
                shake_layers: None,
                calm_colours: DoorOwner::Doors,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CeresDoor {
    pub variant: DoorVariant,
    pub position: Pair<Px>,
    pub cursor: Cursor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub door: CeresDoor,
    pub colours: DoorColours,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub door: CeresDoor,
    pub sounds: Vec<EffectOffer>,
    pub shake: Option<ShakeStart>,
}

impl CeresDoor {
    #[must_use]
    pub fn place(
        variant: DoorVariant,
        position: Pair<Px>,
        stage: Stage,
        program: &DoorProgram,
    ) -> Placement {
        let door = Self {
            variant,
            position,
            cursor: Cursor {
                at: At::Before(program.entry(variant)),
                hold: Frames::ONE,
                counter: None,
            },
        };
        Placement {
            door,
            colours: door.colours(stage),
        }
    }

    #[must_use]
    pub const fn kind(self) -> DoorKind {
        self.variant.kind()
    }

    #[must_use]
    pub const fn facing(self) -> Side {
        self.variant.facing()
    }

    #[must_use]
    pub const fn colours(self, stage: Stage) -> DoorColours {
        DoorColours {
            colours: stage.door_colours(),
            over: match stage {
                Stage::Calm => self.kind().policy().calm_colours,
                Stage::Escape | Stage::Getaway => DoorOwner::Doors,
            },
        }
    }

    #[must_use]
    pub fn advance(
        &mut self,
        inputs: &Inputs,
        rules: &Rules,
        program: &DoorProgram,
    ) -> Option<Run> {
        let run = self.run(inputs, rules, program)?;
        self.variant = run.door.variant;
        self.position = run.door.position;
        self.cursor = run.door.cursor;
        Some(run)
    }

    pub fn run(self, inputs: &Inputs, rules: &Rules, program: &DoorProgram) -> Option<Run> {
        if program.can_admit(self.variant, self.cursor) {
            self.admitted_run(inputs, rules, program)
        } else {
            None
        }
    }

    fn admitted_run(self, &inputs: &Inputs, rules: &Rules, program: &DoorProgram) -> Option<Run> {
        let mut turn = DoorTurn::new(self.position, inputs, rules);
        let ran = types::program::run(self.cursor, program.rows(), &mut turn);
        let cursor = ran
            .after
            .filter(|&cursor| program.can_admit(self.variant, cursor))?;
        let sounds = ran
            .handed
            .iter()
            .filter_map(|event| match event {
                types::program::Event::Signal(DoorSignal::OpeningSound) => {
                    Some(EffectOffer::usual(CueId::Door))
                }
                types::program::Event::Show { .. } | types::program::Event::Spawn(_) => None,
            })
            .collect();
        Some(Run {
            door: Self { cursor, ..self },
            sounds,
            shake: self.shake_start(&inputs, rules),
        })
    }

    fn shake_start(self, inputs: &Inputs, rules: &Rules) -> Option<ShakeStart> {
        let layers = self.kind().policy().shake_layers?;
        inputs.escape_shake(rules).map(|shake| ShakeStart {
            shake,
            layers,
            motion: ShakeMotion::Diagonal,
        })
    }

    #[must_use]
    pub fn presentation(self, program: &DoorProgram) -> Option<&Presentation> {
        program.presentation(self.variant, self.cursor)
    }

    #[must_use]
    pub fn position_beside_ridley(self, program: &DoorProgram) -> Option<Pair<Px>> {
        match self.presentation(program)?.ridley_draw(self.kind()) {
            RidleyDraw::WithRidley => Some(self.position),
            RidleyDraw::Separate => None,
        }
    }

    #[must_use]
    pub fn figure(self, program: &DoorProgram) -> Option<Figure> {
        self.presentation(program)?.figure
    }

    #[must_use]
    pub fn shot_contact(self, rules: &Rules, program: &DoorProgram) -> Option<DoorContact> {
        if self.kind().policy().projectiles == ContactParticipation::Excluded {
            None
        } else {
            let show = self.presentation(program)?;
            Some(match (show.solidity, show.figure) {
                (Solidity::Passable, _) => DoorContact::Passable,
                (Solidity::Solid, None) => DoorContact::WithoutFigure,
                (Solidity::Solid, Some(_)) => DoorContact::Box(self.hitbox(rules)),
            })
        }
    }

    #[must_use]
    pub fn blocking(self, rules: &Rules, program: &DoorProgram) -> Option<Hitbox> {
        if self.kind().policy().movement == ContactParticipation::Excluded {
            None
        } else {
            match self.presentation(program)?.solidity {
                Solidity::Solid => Some(self.hitbox(rules)),
                Solidity::Passable => None,
            }
        }
    }

    fn hitbox(self, rules: &Rules) -> Hitbox {
        Hitbox {
            centre: self.position,
            radius: rules.door_radii[self.kind()],
        }
    }
}
