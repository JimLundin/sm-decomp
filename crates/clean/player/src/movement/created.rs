use crate::movement::getaway::Getaway;
use crate::movement::jump_held::{JumpButton, JumpHeld};
use crate::movement::knockback::Knockback;
use crate::movement::rules::Bounces;
use crate::movement::run::{Carry, Dashing, Run};
use crate::movement::samus::{Choices, Samus, Seat};
use crate::movement::travel::TravelledDistances;
use crate::movement::vertical::{Phase, Vertical};
use crate::pose::{Action, Aim, Body, Gun, Legs, Pose};
use types::{Facing, Position, Side, ZERO};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewSamus {
    pub samus: Samus,
    pub last_draw: JumpButton,
    pub travelled: TravelledDistances,
}

const fn standing_still(facing: Facing) -> Pose {
    Pose {
        body: Body::Upright,
        action: Action::Still,
        facing,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    }
}

const DEFAULT_KNOCKBACK_SIDE: Side = Side::Left;

impl Samus {
    #[must_use]
    pub fn appears(place: Position, facing: Facing) -> NewSamus {
        let pose = standing_still(facing);
        let samus = Self {
            position: place,
            run: Run {
                speed: ZERO,
                way: Side::of(facing),
                carry: Carry::FollowsPad,
                dash: ZERO,
                dashing: Dashing::Off,
            },
            vertical: Vertical {
                speed: ZERO,
                phase: Phase::Ground,
                bounces: Bounces::None,
            },
            pose,
            choices: Choices::starting_in(pose),
            seat: Seat::Unseated,
            jump_held: JumpHeld::NONE,
            knockback: Knockback::spent(DEFAULT_KNOCKBACK_SIDE),
            getaway: Getaway::Idle,
            getaway_release_speed: None,
            pending_proposal: None,
        };
        NewSamus {
            samus,
            last_draw: JumpButton::Up,
            travelled: TravelledDistances::fresh(),
        }
    }

    pub const fn place_at(&mut self, position: Position) {
        self.position = position;
    }

    pub const fn arrive(&mut self, position: Position, facing: Facing) {
        let pose = self.pose;
        self.position = position;
        self.pose = Pose { facing, ..pose };
    }

    pub const fn stand_facing_left(&mut self) {
        self.pose = standing_still(Facing::Left);
        let _ = self.choices.record(Some(self.pose));
    }
}
