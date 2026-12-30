use super::{MovementContent, ProductionFault, Unsupported};
use player::appearance::SpinTurn;
use player::movement::{ElevatorMotion, MovementCinematic};
use player::pose::{ClipEnd, Pose, Sprite};
use serde::{Deserialize, Serialize};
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
        cannon_heading: &dyn Fn(Pose) -> Option<FiringDirection>,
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

fn check_elevator(pose: Pose, elevator: ElevatorMotion) -> Result<(), ProductionFault> {
    if elevator.is_moving() && pose.facing == types::Facing::Screen {
        Err(ProductionFault::Unsupported(Unsupported::ElevatorBody))
    } else {
        Ok(())
    }
}

pub(super) struct MovementPlace<'turn, W> {
    pub inputs: &'turn MovementInputs,
    pub world: &'turn W,
}

pub(super) fn advance_scoped<W: types::World>(
    samus: &mut player::movement::Samus,
    content: &MovementContent,
    rules: &player::movement::MovementRules,
    MovementPlace { inputs, world }: MovementPlace<'_, W>,
) -> Result<Result<player::movement::Outcome, player::movement::Unmoved<W::Reason>>, ProductionFault>
{
    let current_pose = samus.pose;
    let initial = content
        .pose(current_pose)
        .ok_or(ProductionFault::Unsupported(Unsupported::PoseContent(
            current_pose,
        )))?;
    let mut missing = None;
    let mut body = |pose| {
        let Some(radius) = content.radius(pose) else {
            missing = Some(pose);
            return initial.radius;
        };
        radius
    };
    let heading = |pose| content.pose(pose).and_then(|entry| entry.cannon_heading);
    check_elevator(current_pose, inputs.elevator)?;
    let value = step(
        samus,
        &inputs.frame(&heading),
        &mut body,
        StepWorld { world, rules },
    );
    if let Some(pose) = missing {
        return Err(ProductionFault::Unsupported(Unsupported::PoseContent(pose)));
    }
    Ok(value)
}

struct StepWorld<'turn, W> {
    world: &'turn W,
    rules: &'turn player::movement::MovementRules,
}

fn step<W: types::World>(
    samus: &mut player::movement::Samus,
    admitted: &player::movement::MovementFrame<'_>,
    body: &mut dyn FnMut(Pose) -> Radius,
    StepWorld { world, rules }: StepWorld<'_, W>,
) -> Result<player::movement::Outcome, player::movement::Unmoved<W::Reason>> {
    let moves = samus.moves(player::movement::MovementTurn::new(
        admitted, body, world, rules,
    ))?;
    Ok(samus.react(moves, None)?)
}
