use crate::getaway::Slowdown;
use crate::rules::Rules;
use types::{Buttons, ClipEnd, Fixed, Item, Parity, Pose, Radius, Set, Touch, World};

pub struct Frame<'a> {
    pub view_left: types::Px,
    pub getaway_slowdown: Slowdown,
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
    pub body: &'a dyn Fn(Pose) -> Radius,
    pub cannon_heading: &'a dyn Fn(Pose) -> Option<types::FiringDirection>,
}

pub struct Tick<'a, W> {
    pub frame: &'a Frame<'a>,
    pub world: &'a W,
    pub rules: &'a Rules,
    pub reached: Vec<Touch>,
}

impl<'a, W: World> Tick<'a, W> {
    #[must_use]
    pub const fn new(frame: &'a Frame<'a>, world: &'a W, rules: &'a Rules) -> Self {
        Self {
            frame,
            world,
            rules,
            reached: Vec::new(),
        }
    }
}
