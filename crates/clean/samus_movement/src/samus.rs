use crate::collide::{Bounds, Moved, Probe, Stop};
use crate::getaway::{DeferredMotion, Getaway};
use crate::jump_held::JumpHeld;
use crate::knockback::Knockback;
use crate::run::Dashing;
use crate::run::Run;
use crate::tick::Frame;
use crate::vertical::Vertical;
use types::{Action, Aim, Body, Buttons, Cell, Facing, Fixed, Hit, Item, Pose, Position};
use types::{Set, Sprite, Touch, ZERO, button::SHOOT};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Choices {
    pub latest: Pose,
    pub before: Option<Pose>,
}

impl Choices {
    #[must_use]
    pub const fn starting_in(pose: Pose) -> Self {
        Self {
            latest: pose,
            before: None,
        }
    }

    pub(crate) const fn record(&mut self, resolved: Option<Pose>) -> Option<Pose> {
        if let Some(pose) = resolved {
            self.before = Some(self.latest);
            self.latest = pose;
        }
        resolved
    }

    pub(crate) fn carried_on(self, pose: Pose) -> bool {
        pose.action == Action::Spinning && self.before.is_some_and(|older| older.action.spins())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Seat {
    Unseated,
    Seated,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, serde::Serialize, serde::Deserialize)]
pub enum WallTest {
    #[default]
    Neither,
    Readied,
    Kicked,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum StandingAnimation {
    PlaysOn,
    Restarts,
}

impl StandingAnimation {
    pub(crate) const fn of(p: Pose, pad: Buttons) -> Self {
        let unaimed = matches!(
            (p.body, p.action, p.aim),
            (Body::Upright, Action::Still, Aim::Forward)
        );
        if unaimed && pad.any(SHOOT) {
            Self::Restarts
        } else {
            Self::PlaysOn
        }
    }
}

#[must_use]
pub fn sprite(pose: Pose, items: &Set<Item>) -> Sprite {
    let spin = pose.action.spins();
    let suit = items[Item::VariaSuit] || items[Item::GravitySuit];
    if spin && items[Item::ScrewAttack] {
        Sprite::ScrewAttack
    } else if spin && items[Item::SpaceJump] {
        Sprite::SpaceJump
    } else if pose.facing == Facing::Screen && suit {
        Sprite::OtherSuit
    } else {
        Sprite::Plain
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one of the spec's yes-or-no outputs (§1, §1.4), read apart by other domains"
)]
pub struct Outcome {
    pub pose_change: Option<Pose>,
    pub deferred_motion: DeferredMotion,
    pub floor_response: Option<types::FloorResponse>,
    pub touchdown_requests: Vec<types::SoundRequest>,
    pub touchdown_graphics: bool,
    pub pending_aim: Option<types::FiringDirection>,
    pub travelled: types::DirectionalTravels,
    pub wall_test: WallTest,
    pub recorded_choice: Option<Pose>,
    pub standing_animation: StandingAnimation,
    pub sprite: Sprite,
    pub skidding: bool,
    pub reached: Vec<Touch>,
    pub inside: Vec<Cell>,
    pub placed: Option<Fixed>,
    pub position_after_moves: Position,
    pub rising: bool,
    pub dashing_after_moves: Dashing,
    pub dash_began: bool,
    pub dash_lost: bool,
    pub handed_over: bool,
    pub heading_down: bool,
    pub vertical_speed_after_moves: Fixed,
    pub push_started: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Samus {
    pub position: Position,
    pub run: Run,
    pub vertical: Vertical,
    pub pose: Pose,
    pub choices: Choices,
    pub seat: Seat,
    pub jump_held: JumpHeld,
    pub knockback: Knockback,
    pub getaway: Getaway,
    pub getaway_release_speed: Option<Fixed>,
}

impl Samus {
    /// Applies a ring's offer after the actor's turn, or directly if that turn was skipped.
    /// The full time is saved without starting, changing, or advancing the push itself.
    pub const fn apply_ring_push(&mut self, hit: Hit) {
        self.knockback.take(Some(hit));
    }

    pub(crate) fn rides_the_elevator(&self, f: &Frame) -> bool {
        self.pose.facing == Facing::Screen && f.elevator_moving
    }

    pub(crate) fn bounds(&self, f: &Frame) -> Bounds {
        Bounds {
            at: self.position,
            r: (f.body)(self.pose),
        }
    }

    pub(crate) fn horizontal_probe(&self) -> Probe {
        if self.getaway.downward_speed().unwrap_or(self.vertical.speed) == ZERO {
            Probe::Walk
        } else {
            Probe::Move
        }
    }

    pub(crate) fn take_result(&mut self, moved: &Moved) {
        self.position = moved.to;
        if moved.stop == Some(Stop::Seats) {
            self.seat = Seat::Seated;
        }
    }
}
