use crate::appearance::{
    AppearanceMoves, DashReport, DrawVerticalHeading, Figure, MoveEvent, TouchdownGraphics,
};
use crate::equipment::{Equipment, Spin};
use crate::movement::chart::{Choice, Moment, PoseSupport};
use crate::movement::collide::{Bounds, Moved, Probe, Stop};
use crate::movement::getaway::{DeferredMotion, Getaway};
use crate::movement::jump_held::JumpHeld;
use crate::movement::knockback::{Knockback, PushStart};
use crate::movement::pending::PendingProposal;
use crate::movement::rows::AnimationHandover;
use crate::movement::run::{Run, Skid};
use crate::movement::situation::UnknownPose;
use crate::movement::tick::{MovementFrame, MovementTurn};
use crate::movement::vertical::Vertical;
use crate::pose::{Action, Pose, Sprite};
use core::num::Wrapping;
use types::motion::{Ascent, MotionOutputs, PlacementY, Travel, TurnsRound};
use types::suit::Suit;
use types::{Buttons, Cell, Facing, Fixed, Hit, InsideTouch, Item, Parts, Position, ReachedTouch};
use types::{Radius, Set, Touch, World, ZERO, button::SHOOT};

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

    pub(crate) fn is_continuing_spin(self, pose: Pose) -> bool {
        pose.action == Action::Spinning
            && matches!(self.before, Some(older) if older.action.is_spin())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Seat {
    Unseated,
    Seated,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum WallTest {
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
    pub(crate) const fn of(pose: Pose, pad: Buttons) -> Self {
        if pose.is_standing_unaimed() && pad.has_any(SHOOT) {
            Self::Restarts
        } else {
            Self::PlaysOn
        }
    }
}

#[must_use]
pub(crate) fn sprite(pose: Pose, equipment: &Equipment) -> Sprite {
    let spin = if pose.action.is_spin() {
        equipment.spin()
    } else {
        Spin::Plain
    };
    match spin {
        Spin::ScrewAttack => Sprite::ScrewAttack,
        Spin::SpaceJump => Sprite::SpaceJump,
        Spin::Plain => {
            if pose.facing == Facing::Screen && equipment.suit() != Suit::Power {
                Sprite::OtherSuit
            } else {
                Sprite::Plain
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    pub pose_change: Option<Pose>,
    pub deferred_motion: DeferredMotion,
    pub floor_response: Option<crate::movement::touchdown::FloorResponse>,
    pub touchdown_requests: Vec<sound::EffectOffer>,
    pub touchdown_graphics: TouchdownGraphics,
    pub pending_aim: Option<types::weapons::FiringDirection>,
    pub travelled: crate::movement::travel::DirectionalTravels,
    pub wall_test: WallTest,
    pub recorded_choice: Option<Pose>,
    pub standing_animation: StandingAnimation,
    pub sprite: Sprite,
    pub skidding: Skid,
    pub reached: Vec<ReachedTouch>,
    pub inside: Vec<InsideTouch>,
    pub placed: Option<Fixed>,
    pub position_after_moves: Position,
    pub rising: Ascent,
    pub dash: DashReport,
    pub handed_over: AnimationHandover,
    pub heading_down: DrawVerticalHeading,
    pub speed_y_after: Fixed,
    pub push_started: PushStart,
}

impl Outcome {
    #[must_use]
    pub fn reached_touches(&self) -> Vec<Touch> {
        self.reached.iter().map(|reached| reached.touch).collect()
    }

    pub fn inside_cells(&self) -> impl Iterator<Item = Cell> {
        self.inside.iter().map(|inside| inside.cell)
    }

    #[must_use]
    pub fn completed_motion(&self, current: &Samus) -> MotionOutputs {
        MotionOutputs {
            placed: self
                .placed
                .map(Parts::pixel)
                .map(|Wrapping(pixel)| PlacementY(pixel)),
            turns: TurnsRound {
                skid: match self.skidding {
                    Skid::Skidding => Travel::Backwards,
                    Skid::NoSkid => Travel::WithFacing,
                },
                moonwalk: if current.pose.action == Action::Moonwalking {
                    Travel::Backwards
                } else {
                    Travel::WithFacing
                },
                push: match current.knockback.push {
                    Some(_) => Travel::Backwards,
                    None => Travel::WithFacing,
                },
            },
            leap: if current.pose.action == Action::Leaping {
                Travel::Backwards
            } else {
                Travel::WithFacing
            },
            ascent: self.rising,
        }
    }

    #[must_use]
    pub const fn is_skidding(&self) -> bool {
        matches!(self.skidding, Skid::Skidding)
    }

    #[must_use]
    pub const fn is_rising(&self) -> bool {
        matches!(self.rising, Ascent::Rising)
    }

    #[must_use]
    pub fn appearance_moves(&self) -> Set<MoveEvent> {
        Set::from_fn(|event| match event {
            MoveEvent::StandingRestart => self.standing_animation == StandingAnimation::Restarts,
            MoveEvent::WallJumpReadied => self.wall_test == WallTest::Readied,
            MoveEvent::HandedOver => self.handed_over == AnimationHandover::HandedOver,
            MoveEvent::PushStarted => self.push_started == PushStart::Started,
            MoveEvent::ForcedRecoil => self.deferred_motion == DeferredMotion::Clear,
        })
    }

    #[must_use]
    pub fn touchdown_moves(&self, at: Position) -> AppearanceMoves {
        AppearanceMoves::Moved {
            pose_change: self.pose_change.map(|pose| Figure {
                pose,
                sprite: self.sprite,
            }),
            centre: types::Pair {
                x: at.x.pixel(),
                y: at.y.pixel(),
            },
            touchdown: self.touchdown_graphics,
        }
    }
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
    #[serde(default)]
    pub pending_proposal: Option<PendingProposal>,
}

impl Samus {
    pub const fn place(&mut self, at: Position) {
        self.position = at;
    }

    pub const fn place_at_height(&mut self, y: Fixed) {
        self.position = Position {
            x: self.position.x,
            y,
        };
    }

    pub const fn hold_jump(&mut self, held: JumpHeld) {
        self.jump_held = held;
    }

    pub(crate) const fn reported_speed_y(&self) -> Fixed {
        match self.getaway.downward_speed() {
            Some(speed) => speed,
            None => self.vertical.speed,
        }
    }

    pub(crate) const fn adopt_pose(&mut self, pose: Pose) {
        self.pose = pose;
    }

    pub const fn face(&mut self, facing: Facing) {
        let pose = self.pose;
        self.pose = Pose { facing, ..pose };
    }

    pub const fn apply_ring_push(&mut self, hit: Hit) {
        self.knockback.take(Some(hit));
    }

    pub fn hold_ordinary_proposal(
        &mut self,
        held: Buttons,
        pressed: Buttons,
        items: Set<Item>,
    ) -> Result<Option<Choice>, UnknownPose> {
        let moment = Moment {
            pad: held,
            pressed,
            items,
            animation_ends: None,
            speed: self.run.speed,
            support: if self.vertical.is_on_ground() {
                PoseSupport::Grounded
            } else {
                PoseSupport::Airborne
            },
            met: None,
        };
        let proposal = moment.ordinary_proposal(self.pose)?;
        if proposal.is_some() {
            self.pending_proposal = Some(PendingProposal::new(self.pose, moment));
        }
        Ok(proposal)
    }

    pub(crate) fn is_riding_elevator(&self, f: &MovementFrame) -> bool {
        self.pose.facing == Facing::Screen && f.elevator.is_moving()
    }

    pub(crate) fn bounds<W: World, B: FnMut(Pose) -> Radius>(
        &self,
        t: &mut MovementTurn<W, B>,
    ) -> Bounds {
        Bounds {
            at: self.position,
            r: t.radius(self.pose),
        }
    }

    pub(crate) fn horizontal_probe(&self) -> Probe {
        if self.reported_speed_y() == ZERO {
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
