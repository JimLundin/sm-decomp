use crate::movement::getaway::GetawaySlowdown;
use crate::movement::rules::MovementRules;
use types::{Buttons, ClipEnd, Fixed, Item, Parity, Pose, Radius, Set, Touch, World};

pub struct MovementFrame<'a> {
    pub view_left: types::Px,
    pub getaway_slowdown: GetawaySlowdown,
    pub getaway_carry: Fixed,
    pub sprite_before_movement: types::Sprite,
    pub cinematic_active: bool,
    pub pad: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    pub spin_turned_far: bool,
    pub elevator_moving: bool,
    pub parity: Parity,
    pub animation_ends: Option<ClipEnd>,
    pub cannon_heading: &'a dyn Fn(Pose) -> Option<crate::movement::change::FiringDirection>,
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
