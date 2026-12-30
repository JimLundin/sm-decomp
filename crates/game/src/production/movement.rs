use super::{MovementContent, ProductionFault, Unsupported};
use player::appearance::SpinTurn;
use player::movement::{ElevatorMotion, MovementCinematic};
use player::pose::{ClipEnd, Pose, Sprite};
use serde::{Deserialize, Serialize};
use tilemap::{MotionRefusal, RoomWorld};
use types::weapons::FiringDirection;
use types::{Buttons, Item, Parity, Radius, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovementInputs {
    pub sprite_before_movement: Sprite,
    #[serde(rename = "cinematic_active")]
    pub cinematic: MovementCinematic,
    pub pad: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    #[serde(rename = "spin_turned_far")]
    pub spin_turn: SpinTurn,
    #[serde(rename = "elevator_moving")]
    pub elevator: ElevatorMotion,
    pub parity: Parity,
    pub animation_ends: Option<ClipEnd>,
}

impl MovementInputs {
    #[must_use]
    pub fn frame(
        self,
        cannon_heading: &impl Fn(Pose) -> Option<FiringDirection>,
    ) -> player::movement::MovementFrame<'_> {
        player::movement::MovementFrame {
            sprite_before_movement: self.sprite_before_movement,
            cinematic: self.cinematic,
            pad: self.pad,
            pressed: self.pressed,
            items: self.items.into(),
            spin_turn: self.spin_turn,
            elevator: self.elevator,
            parity: self.parity,
            animation_ends: self.animation_ends,
            view_left: core::num::Wrapping(0),
            getaway_slowdown: player::movement::GetawaySlowdown::NONE,
            getaway_carry: types::ZERO,
            cannon_heading,
        }
    }
}

impl MovementInputs {
    fn with_frame<Ran>(
        self,
        cannon_heading: impl Fn(Pose) -> Option<FiringDirection>,
        run: impl FnOnce(&player::movement::MovementFrame<'_>) -> Ran,
    ) -> Ran {
        run(&self.frame(&cannon_heading))
    }
}

fn check_elevator(pose: Pose, elevator: ElevatorMotion) -> Result<(), ProductionFault> {
    if elevator.is_moving() && pose.facing == types::Facing::Screen {
        Err(ProductionFault::Unsupported(Unsupported::ElevatorBody))
    } else {
        Ok(())
    }
}

pub(super) struct Scope<'a> {
    pub content: &'a MovementContent,
    pub rules: &'a player::movement::MovementRules,
}

pub(super) fn advance_scoped(
    samus: &mut player::movement::Samus,
    Scope { content, rules }: Scope<'_>,
    inputs: &MovementInputs,
    world: &RoomWorld<'_>,
) -> Result<
    Result<player::movement::Outcome, player::movement::Unmoved<MotionRefusal>>,
    ProductionFault,
> {
    let current_pose = samus.pose;
    let initial = content
        .pose(current_pose)
        .ok_or(ProductionFault::Unsupported(Unsupported::PoseContent(
            current_pose,
        )))?;
    let mut missing = None;
    check_elevator(current_pose, inputs.elevator)?;
    let value = inputs.with_frame(
        |pose| content.pose(pose).and_then(|entry| entry.cannon_heading),
        |frame| {
            step(
                samus,
                frame,
                |pose| match content.radius(pose) {
                    Some(radius) => radius,
                    None => {
                        missing = Some(pose);
                        initial.radius
                    }
                },
                Surroundings { world, rules },
            )
        },
    );
    if let Some(pose) = missing {
        return Err(ProductionFault::Unsupported(Unsupported::PoseContent(pose)));
    }
    Ok(value)
}

struct Surroundings<'a> {
    world: &'a RoomWorld<'a>,
    rules: &'a player::movement::MovementRules,
}

fn step(
    samus: &mut player::movement::Samus,
    admitted: &player::movement::MovementFrame<'_>,
    mut body: impl FnMut(Pose) -> Radius,
    Surroundings { world, rules }: Surroundings<'_>,
) -> Result<player::movement::Outcome, player::movement::Unmoved<MotionRefusal>> {
    let moves = samus.moves(player::movement::MovementTurn::new(
        admitted, &mut body, world, rules,
    ))?;
    Ok(samus.react(moves, None)?)
}
