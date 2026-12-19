use crate::appearance::SpinTurn;
use crate::equipment::Equipment;
use crate::movement::getaway::GetawaySlowdown;
use crate::movement::rules::MovementRules;
use crate::pose::{ClipEnd, Pose};
use serde::{Deserialize, Serialize};
use types::{Buttons, Fixed, Parity, Radius, Touch, World};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum MovementCinematic {
    Active,
    #[default]
    Inactive,
}

types::stored_choice!(MovementCinematic, false => Inactive, true => Active);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum ElevatorMotion {
    Moving,
    #[default]
    Held,
}

types::stored_choice!(ElevatorMotion, false => Held, true => Moving);

impl ElevatorMotion {
    #[must_use]
    pub const fn is_moving(self) -> bool {
        matches!(self, Self::Moving)
    }
}

pub struct MovementFrame<'a> {
    pub view_left: types::Px,
    pub getaway_slowdown: GetawaySlowdown,
    pub getaway_carry: Fixed,
    pub sprite_before_movement: crate::pose::Sprite,
    pub cinematic: MovementCinematic,
    pub pad: Buttons,
    pub pressed: Buttons,
    pub items: Equipment,
    pub spin_turn: SpinTurn,
    pub elevator: ElevatorMotion,
    pub parity: Parity,
    pub animation_ends: Option<ClipEnd>,
    pub cannon_heading: &'a dyn Fn(Pose) -> Option<types::weapons::FiringDirection>,
}

pub struct MovementTurn<'a, W> {
    pub(crate) frame: &'a MovementFrame<'a>,
    pub(crate) body: &'a mut dyn FnMut(Pose) -> Radius,
    pub(crate) world: &'a W,
    pub(crate) rules: &'a MovementRules,
    pub(crate) reached: Vec<Touch>,
}

impl<'a, W: World> MovementTurn<'a, W> {
    #[must_use]
    pub const fn new(
        frame: &'a MovementFrame<'a>,
        body: &'a mut dyn FnMut(Pose) -> Radius,
        world: &'a W,
        rules: &'a MovementRules,
    ) -> Self {
        Self {
            frame,
            body,
            world,
            rules,
            reached: Vec::new(),
        }
    }
}

impl<W> MovementTurn<'_, W> {
    pub(crate) fn radius(&mut self, pose: Pose) -> Radius {
        (self.body)(pose)
    }
}
