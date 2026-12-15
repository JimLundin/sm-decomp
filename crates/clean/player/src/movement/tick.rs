use crate::appearance::SpinTurn;
use crate::movement::getaway::GetawaySlowdown;
use crate::movement::rules::MovementRules;
use crate::pose::{ClipEnd, Pose};
use serde::{Deserialize, Serialize};
use types::{Buttons, Fixed, Item, Parity, Radius, Set, Touch, World};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum MovementCinematic {
    Active,
    #[default]
    Inactive,
}

impl From<bool> for MovementCinematic {
    fn from(active: bool) -> Self {
        if active { Self::Active } else { Self::Inactive }
    }
}

impl From<MovementCinematic> for bool {
    fn from(cinematic: MovementCinematic) -> Self {
        cinematic == MovementCinematic::Active
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum ElevatorMotion {
    Moving,
    #[default]
    Held,
}

impl From<bool> for ElevatorMotion {
    fn from(moving: bool) -> Self {
        if moving { Self::Moving } else { Self::Held }
    }
}

impl From<ElevatorMotion> for bool {
    fn from(elevator: ElevatorMotion) -> Self {
        elevator == ElevatorMotion::Moving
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
    pub items: Set<Item>,
    pub spin_turn: SpinTurn,
    pub elevator: ElevatorMotion,
    pub parity: Parity,
    pub animation_ends: Option<ClipEnd>,
    pub cannon_heading: &'a dyn Fn(Pose) -> Option<crate::pose::FiringDirection>,
}

pub struct Tick<'a, W> {
    pub frame: &'a MovementFrame<'a>,
    pub body: &'a mut dyn FnMut(Pose) -> Radius,
    pub world: &'a W,
    pub rules: &'a MovementRules,
    pub reached: Vec<Touch>,
}

impl<'a, W: World> Tick<'a, W> {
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

impl<W> Tick<'_, W> {
    pub(crate) fn radius(&mut self, pose: Pose) -> Radius {
        (self.body)(pose)
    }
}
