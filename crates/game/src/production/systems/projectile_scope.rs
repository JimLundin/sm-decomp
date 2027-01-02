use super::{
    AdmissionFault, Admitted, Bus, Content, EarlierTurns, FrameInput, ProductionFault,
    ProjectileContent, ProjectileFrame, ProjectileOutputs, System, Unsupported, scene_scope::Other,
};
use crate::production::{
    Context, Production, intro_missile_scope, played::intro_missiles, weapons,
};
use crate::weapons_projectiles_bridge::PowerContent;
use crate::{IntroState, ModeState, State};
use flow::modes::OpeningMusicState;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct Scope {
    pub shots: Box<projectiles::State>,
    pub before: EarlierTurns,
    pub other: Other,
    turn: Turn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Turn {
    Ordinary(Arc<PowerContent>),
    Intro {
        state: Box<intro_missile_scope::State>,
        content: Arc<intro_missiles::Content>,
    },
}

impl Scope {
    pub(super) fn admit(
        mut world: State<OpeningMusicState>,
        before: EarlierTurns,
        inputs: &mut Context,
    ) -> Result<Admitted, AdmissionFault> {
        let shots = world
            .projectiles
            .take()
            .ok_or(AdmissionFault::MissingSystemState(System::Projectiles))?;
        let turn = match (world.mode.take(), inputs.content.projectiles.take()) {
            (None, Some(ProjectileContent::Ordinary(content))) => {
                content
                    .validate_state(&shots)
                    .map_err(AdmissionFault::Weapons)?;
                Ok(Turn::Ordinary(Arc::from(content)))
            }
            (
                Some(ModeState::Intro(IntroState::Missiles(state))),
                Some(ProjectileContent::IntroMissiles(content)),
            ) => Ok(Turn::Intro {
                state,
                content: Arc::from(content),
            }),
            _ => Err(AdmissionFault::WrongScope),
        }?;
        Ok(Admitted::Projectiles(Box::new(Self {
            shots,
            before,
            other: world.into(),
            turn,
        })))
    }

    pub(super) fn checkpoint(&self) -> State<OpeningMusicState> {
        let mode = match &self.turn {
            Turn::Ordinary(_) => None,
            Turn::Intro { state, .. } => {
                Some(ModeState::Intro(IntroState::Missiles(state.clone())))
            }
        };
        State {
            mode,
            figure: self.before.figure,
            projectiles: Some(self.shots.clone()),
            ..State::from(self.other.clone())
        }
    }

    pub(in crate::production) fn advance(
        &mut self,
        inputs: &Context,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        let mut next = self.clone();
        let bus = next.before.advance(
            (&mut next.other.carried, next.other.progress.as_mut()),
            inputs,
            input,
        )?;
        let frame = input.projectiles.ok_or(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Projectiles),
        ))?;
        let output = next.step(frame, inputs.rules.projectiles)?;
        *self = next;
        Ok(Bus {
            projectiles: Some(output),
            ..bus
        })
    }

    fn step(
        &mut self,
        frame: ProjectileFrame<'_>,
        rules: projectiles::Rules,
    ) -> Result<ProjectileOutputs, ProductionFault> {
        match (&mut self.turn, frame) {
            (Turn::Ordinary(content), ProjectileFrame::Power(input)) => input
                .advance(&mut self.shots, content, rules)
                .map(ProjectileOutputs::Power),
            (Turn::Ordinary(content), ProjectileFrame::Ordinary { shot, drawing }) => {
                weapons::ShotOwner {
                    state: &mut self.shots,
                    shot,
                    content,
                    rules,
                }
                .advance(drawing)
                .map(shot_outputs)
            }
            (Turn::Intro { state, content }, ProjectileFrame::IntroMissiles(input)) => {
                intro_missile_scope::advance(
                    intro_missile_scope::Fight {
                        weapons: &mut self.shots,
                        state,
                    },
                    input,
                    content,
                    rules,
                )
                .map(|output| ProjectileOutputs::IntroMissiles(Box::new(output)))
            }
            _ => Err(ProductionFault::WrongScope),
        }
    }
}

impl Content {
    pub(in crate::production) fn install_projectiles(&mut self, scope: &Scope) {
        self.projectiles = Some(match &scope.turn {
            Turn::Ordinary(content) => ProjectileContent::Ordinary(Box::new((**content).clone())),
            Turn::Intro { content, .. } => {
                ProjectileContent::IntroMissiles(Box::new((**content).clone()))
            }
        });
    }
}

impl Production {
    pub(in crate::production) fn projectile_scope(&self) -> Option<&Scope> {
        let Admitted::Projectiles(scope) = &self.admitted else {
            return None;
        };
        Some(scope)
    }

    #[must_use]
    pub fn intro_missiles(&self) -> Option<&intro_missile_scope::State> {
        if let Some(scope) = self.projectile_scope() {
            return match &scope.turn {
                Turn::Intro { state, .. } => Some(state),
                Turn::Ordinary(_) => None,
            };
        }
        let ModeState::Intro(IntroState::Missiles(state)) = self.mode()? else {
            return None;
        };
        Some(state)
    }
}

fn shot_outputs(weapons::ShotTurn { weapons, drawing }: weapons::ShotTurn) -> ProjectileOutputs {
    match drawing {
        Some(picture) => ProjectileOutputs::Drawing(Box::new(weapons::ShotDrawingOutputs {
            weapons,
            pictures: picture.pictures,
            first_sprite: picture.first_sprite,
            batch: picture.batch,
        })),
        None => ProjectileOutputs::Contact(weapons),
    }
}
