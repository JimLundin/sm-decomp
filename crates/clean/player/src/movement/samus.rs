use crate::appearance::{
    AppearanceMoves, DashReport, DrawVerticalHeading, Figure, MoveEvent, TouchdownGraphics,
};
use crate::equipment::{Equipment, Spin};
use crate::movement::chart::{Choice, Moment};
use crate::movement::collide::{Bounds, Moved, Probe, Stop};
use crate::movement::getaway::{DeferredMotion, Getaway};
use crate::movement::jump_held::JumpHeld;
use crate::movement::knockback::{Knockback, PushStart};
use crate::movement::pending::PendingProposal;
use crate::movement::rows::AnimationHandover;
use crate::movement::run::Run;
use crate::movement::situation::UnknownPose;
use crate::movement::tick::{MovementFrame, MovementTurn};
use crate::movement::vertical::Vertical;
use crate::pose::{Action, Aim, Body, Pose, Sprite};
use types::suit::Suit;
use types::{Buttons, Cell, Facing, Fixed, Hit, Item, Parts, Position};
use types::{Set, Touch, World, ZERO, button::SHOOT};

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
        pose.action == Action::Spinning
            && matches!(self.before, Some(older) if older.action.spins())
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
pub(crate) fn sprite(pose: Pose, equipment: &Equipment) -> Sprite {
    match (pose.action.spins(), equipment.spin()) {
        (true, Spin::ScrewAttack) => Sprite::ScrewAttack,
        (true, Spin::SpaceJump) => Sprite::SpaceJump,
        _ if pose.facing == Facing::Screen && equipment.suit() != Suit::Power => Sprite::OtherSuit,
        _ => Sprite::Plain,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum Skid {
    NoSkid,
    Skidding,
}

types::stored_choice!(Skid, false => NoSkid, true => Skidding);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum Rise {
    NotRising,
    Rising,
}

types::stored_choice!(Rise, false => NotRising, true => Rising);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Outcome {
    pub pose_change: Option<Pose>,
    pub deferred_motion: DeferredMotion,
    pub floor_response: Option<crate::movement::touchdown::FloorResponse>,
    pub touchdown_requests: Vec<types::SoundRequest>,
    pub touchdown_graphics: TouchdownGraphics,
    pub pending_aim: Option<types::weapons::FiringDirection>,
    pub travelled: crate::movement::travel::DirectionalTravels,
    pub wall_test: WallTest,
    pub recorded_choice: Option<Pose>,
    pub standing_animation: StandingAnimation,
    pub sprite: Sprite,
    pub skidding: Skid,
    pub reached: Vec<Touch>,
    pub inside: Vec<Cell>,
    pub placed: Option<Fixed>,
    pub position_after_moves: Position,
    pub rising: Rise,
    pub dash: DashReport,
    pub handed_over: AnimationHandover,
    pub heading_down: DrawVerticalHeading,
    pub vertical_speed_after_moves: Fixed,
    pub push_started: PushStart,
}

impl Outcome {
    #[must_use]
    pub const fn is_skidding(&self) -> bool {
        matches!(self.skidding, Skid::Skidding)
    }

    #[must_use]
    pub const fn is_rising(&self) -> bool {
        matches!(self.rising, Rise::Rising)
    }

    #[must_use]
    pub fn appearance_moves(&self) -> Set<MoveEvent> {
        let mut moves = Set::default();
        moves[MoveEvent::StandingRestart] = self.standing_animation == StandingAnimation::Restarts;
        moves[MoveEvent::WallJumpReadied] = self.wall_test == WallTest::Readied;
        moves[MoveEvent::HandedOver] = self.handed_over == AnimationHandover::HandedOver;
        moves[MoveEvent::PushStarted] = self.push_started == PushStart::Started;
        moves[MoveEvent::ForcedRecoil] = self.deferred_motion == DeferredMotion::Clear;
        moves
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
            support: (!self.vertical.on_ground()).into(),
            met: None,
        };
        let proposal = moment.ordinary_proposal(self.pose)?;
        if proposal.is_some() {
            self.pending_proposal = Some(PendingProposal::new(self.pose, moment));
        }
        Ok(proposal)
    }

    pub(crate) fn rides_the_elevator(&self, f: &MovementFrame) -> bool {
        self.pose.facing == Facing::Screen && f.elevator.is_moving()
    }

    pub(crate) fn bounds<W: World>(&self, t: &mut MovementTurn<W>) -> Bounds {
        Bounds {
            at: self.position,
            r: t.radius(self.pose),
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
