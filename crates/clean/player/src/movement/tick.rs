use crate::appearance::SpinTurn;
use crate::equipment::Equipment;
use crate::movement::getaway::GetawaySlowdown;
use crate::movement::rules::MovementRules;
use crate::pose::{ClipEnd, Pose};
use serde::{Deserialize, Serialize};
use types::{Buttons, Fixed, Parity, Radius, ReachedTouch, World};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MovementCinematic {
    Active,
    #[default]
    Inactive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElevatorMotion {
    Moving,
    Held,
}

impl ElevatorMotion {
    #[must_use]
    pub const fn is_moving(self) -> bool {
        matches!(self, Self::Moving)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementFrame {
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
}

pub struct MovementTurn<'a, W, B> {
    pub(crate) frame: &'a MovementFrame,
    pub(crate) body: B,
    pub(crate) world: &'a W,
    pub(crate) rules: &'a MovementRules,
    pub(crate) reached: Vec<ReachedTouch>,
}

impl<'a, W: World, B: FnMut(Pose) -> Radius> MovementTurn<'a, W, B> {
    #[must_use]
    pub const fn new(
        frame: &'a MovementFrame,
        body: B,
        world: &'a W,
        rules: &'a MovementRules,
    ) -> Self {
        MovementTurn {
            frame,
            body,
            world,
            rules,
            reached: Vec::new(),
        }
    }
}

impl<W, B: FnMut(Pose) -> Radius> MovementTurn<'_, W, B> {
    pub(crate) fn radius(&mut self, pose: Pose) -> Radius {
        (self.body)(pose)
    }
}
