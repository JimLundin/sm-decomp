use super::{MovementContent, ProductionFault, Unsupported};
use player::movement::FiringDirection;
use serde::{Deserialize, Serialize};
use types::{Buttons, ClipEnd, Item, Parity, Pose, Radius, Set, Sprite};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovementInputs {
    pub sprite_before_movement: Sprite,
    pub cinematic_active: bool,
    pub pad: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    pub spin_turned_far: bool,
    pub elevator_moving: bool,
    pub parity: Parity,
    pub animation_ends: Option<ClipEnd>,
}

impl MovementInputs {
    #[must_use]
    pub const fn frame<'a>(
        &self,
        cannon_heading: &'a dyn Fn(Pose) -> Option<FiringDirection>,
    ) -> player::movement::MovementFrame<'a> {
        player::movement::MovementFrame {
            sprite_before_movement: self.sprite_before_movement,
            cinematic_active: self.cinematic_active,
            pad: self.pad,
            pressed: self.pressed,
            items: self.items,
            spin_turned_far: self.spin_turned_far,
            elevator_moving: self.elevator_moving,
            parity: self.parity,
            animation_ends: self.animation_ends,
            view_left: core::num::Wrapping(0),
            getaway_slowdown: player::movement::GetawaySlowdown::NONE,
            getaway_carry: types::ZERO,
            cannon_heading,
        }
    }
}

fn check_elevator(pose: Pose, elevator_moving: bool) -> Result<(), ProductionFault> {
    if elevator_moving && pose.facing == types::Facing::Screen {
        return Err(ProductionFault::Unsupported(Unsupported::ElevatorBody));
    }
    Ok(())
}

fn with_pose_content<R>(
    current_pose: Pose,
    content: &MovementContent,
    operation: impl FnOnce(
        &mut dyn FnMut(Pose) -> Radius,
        &dyn Fn(Pose) -> Option<FiringDirection>,
    ) -> Result<R, ProductionFault>,
) -> Result<R, ProductionFault> {
    let initial = content
        .pose(current_pose)
        .ok_or(ProductionFault::Unsupported(Unsupported::PoseContent(
            current_pose,
        )))?;
    let mut missing = None;
    let mut body = |pose| {
        content.pose(pose).map_or_else(
            || {
                missing = Some(pose);
                initial.radius
            },
            |entry| entry.radius,
        )
    };
    let heading = |pose| content.pose(pose).and_then(|entry| entry.cannon_heading);
    let value = operation(&mut body, &heading)?;
    if let Some(pose) = missing {
        return Err(ProductionFault::Unsupported(Unsupported::PoseContent(pose)));
    }
    Ok(value)
}

pub(super) fn advance_scoped<W: types::World>(
    samus: &mut player::movement::Samus,
    content: &MovementContent,
    rules: &player::movement::MovementRules,
    inputs: &MovementInputs,
    world: &W,
) -> Result<Result<player::movement::Outcome, player::movement::Unmoved<W::Reason>>, ProductionFault>
{
    let pose = samus.pose;
    with_pose_content(pose, content, |body, heading| {
        check_elevator(pose, inputs.elevator_moving)?;
        Ok(step(samus, &inputs.frame(heading), body, world, rules))
    })
}

fn step<W: types::World>(
    samus: &mut player::movement::Samus,
    admitted: &player::movement::MovementFrame<'_>,
    body: &mut dyn FnMut(Pose) -> Radius,
    world: &W,
    rules: &player::movement::MovementRules,
) -> Result<player::movement::Outcome, player::movement::Unmoved<W::Reason>> {
    let moves = samus.moves(admitted, body, world, rules)?;
    Ok(samus.react(moves, None)?)
}
