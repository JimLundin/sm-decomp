use crate::appearance::DrawVerticalHeading;
use crate::equipment::Equipment;
use crate::movement::collide::{Moved, vertical_heading};
use crate::movement::rows::{Doing, Footing, Met};
use crate::movement::rules::{Bounce, Bounces, MovementRules};
use crate::movement::tick::{MovementFrame, MovementTurn};
use crate::movement::touchdown::{FloorResponse, FloorResponseKind};
use crate::pose::Pose;
use core::num::Wrapping;
use types::button::JUMP;
use types::motion::Ascent;
use types::{Buttons, Fixed, Heading, Item, Parts, Radius, VerticalSpeed, World, ZERO};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    Ground,
    GroundFalling,
    Rising,
    Falling,
    Moonfall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Vertical {
    pub speed: Fixed,
    pub phase: Phase,
    pub bounces: Bounces,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Course {
    Pulled,
    BallMoves,
    InTheAir,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VerticalTravel {
    Clear,
    AtFloor,
    AtCeiling,
}

impl VerticalTravel {
    pub(crate) fn of(by: Fixed, moved: &Moved) -> Self {
        match (moved.stop, vertical_heading(by)) {
            (None, _) => Self::Clear,
            (Some(_), Heading::Up) => Self::AtCeiling,
            (Some(_), Heading::Down | Heading::Left | Heading::Right) => Self::AtFloor,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Contact {
    WallKick,
    Hop,
    Bounce(Bounce),
    Land,
}

impl Contact {
    #[must_use]
    pub(crate) const fn is_rising(self) -> bool {
        matches!(self, Self::WallKick | Self::Hop | Self::Bounce(_))
    }
}

impl Vertical {
    #[must_use]
    pub const fn is_on_ground(self) -> bool {
        matches!(self.phase, Phase::Ground | Phase::GroundFalling)
    }

    pub(crate) fn has_motion(self) -> bool {
        self.speed != ZERO || self.phase == Phase::GroundFalling
    }

    pub(crate) fn ascent(self) -> Ascent {
        match self.phase {
            Phase::Rising => Ascent::Rising,
            Phase::Ground => self.ground_ascent(),
            Phase::GroundFalling | Phase::Falling | Phase::Moonfall => Ascent::NotRising,
        }
    }

    fn ground_ascent(self) -> Ascent {
        if self.speed.is_negative() {
            Ascent::Rising
        } else {
            Ascent::NotRising
        }
    }

    fn ground_heading(self) -> DrawVerticalHeading {
        if !self.speed.is_negative() && self.speed != ZERO {
            DrawVerticalHeading::Down
        } else {
            DrawVerticalHeading::NotDown
        }
    }

    pub(crate) fn drawing_heading(self) -> DrawVerticalHeading {
        match self.phase {
            Phase::Falling | Phase::GroundFalling => DrawVerticalHeading::Down,
            Phase::Ground => self.ground_heading(),
            Phase::Rising | Phase::Moonfall => DrawVerticalHeading::NotDown,
        }
    }

    fn rise(&mut self, v: Fixed) {
        self.phase = Phase::Rising;
        self.speed = -v;
    }

    pub(crate) fn jump(&mut self, dash: Fixed, equipment: &Equipment, rules: &MovementRules) {
        self.rise(rules.rise_speed(rules.jump, equipment.switched_on(), dash));
    }

    pub(crate) const fn fall_from_rest(&mut self) {
        self.phase = Phase::Falling;
        self.speed = ZERO;
    }

    pub(crate) const fn stand(&mut self) {
        self.phase = Phase::Ground;
        self.speed = ZERO;
    }

    pub(crate) fn recoil(&mut self, r: &MovementRules) {
        self.rise(r.push_rise);
    }

    pub(crate) const fn handed_back(&mut self) {
        self.phase = if self.is_on_ground() {
            Phase::GroundFalling
        } else {
            Phase::Falling
        };
        self.speed = ZERO;
    }

    pub(crate) const fn leap(&mut self) {
        if self.is_on_ground() {
            self.phase = Phase::Moonfall;
        }
    }

    pub(crate) fn end_rise(&mut self, doing: Doing, pad: Buttons) {
        if self.phase == Phase::Rising
            && (!pad.has_any(JUMP)
                && matches!(
                    doing,
                    Doing::StraightJump | Doing::Spinning | Doing::WallJumping | Doing::Hop
                )
                || !self.speed.is_negative() && self.speed != ZERO)
        {
            self.fall_from_rest();
        }
    }

    pub(crate) fn space_jump(
        &mut self,
        doing: Doing,
        dash: Fixed,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) {
        let &MovementTurn {
            rules: r, frame: f, ..
        } = t;
        let Wrapping(speed) = self.speed.to_8_8();
        if self.phase == Phase::Falling
            && doing == Doing::Spinning
            && f.pressed.has_any(JUMP)
            && f.items.switched_on().contains(Item::SpaceJump)
            && r.space_jump.contains(&speed)
        {
            self.jump(dash, &t.frame.items, t.rules);
        }
    }

    pub(crate) fn spin_from_turn(
        &mut self,
        dash: Fixed,
        frame: &MovementFrame,
        rules: &MovementRules,
    ) {
        if frame.pressed.has_any(JUMP) {
            self.jump(dash, &frame.items, rules);
        } else {
            self.phase = Phase::Moonfall;
            self.speed = ZERO;
        }
    }

    pub(crate) const fn settle_on_ground(&mut self) {
        if !self.is_on_ground() {
            self.phase = Phase::Ground;
        }
    }

    pub(crate) fn course(self, footing: Footing) -> Course {
        if self.is_on_ground()
            && !(self.has_motion() && matches!(footing, Footing::ChangingShape | Footing::Ball))
            || self.phase == Phase::Moonfall && footing == Footing::Turning
        {
            Course::Pulled
        } else if self.is_on_ground() && footing == Footing::Ball {
            Course::BallMoves
        } else {
            Course::InTheAir
        }
    }

    pub(crate) fn grow(&mut self, r: &MovementRules) {
        if self.phase == Phase::Moonfall || self.speed.pixel() != r.fall_settle_px {
            self.speed += r.gravity;
        }
    }

    fn walk_off(&mut self) {
        if self.speed.is_negative() {
            self.phase = Phase::Rising;
        } else {
            self.fall_from_rest();
        }
        self.bounces = Bounces::None;
    }

    pub(crate) fn floor_stop(
        self,
        course: Course,
        travel: VerticalTravel,
        footing: Footing,
    ) -> Option<FloorResponse> {
        let VerticalTravel::AtFloor = travel else {
            return None;
        };
        let kind = match (course, footing) {
            (_, Footing::Turning) => Some(FloorResponseKind::TurningStops),
            (Course::BallMoves, _) => Some(FloorResponseKind::GroundedBallStops),
            (Course::InTheAir, Footing::ChangingShape) => {
                Some(FloorResponseKind::ChangingBodyStops)
            }
            (Course::Pulled | Course::InTheAir, _) => None,
        }?;
        Some(FloorResponse {
            kind,
            speed: VerticalSpeed(self.speed),
        })
    }

    pub(crate) const fn end_move(
        &mut self,
        course: Course,
        travel: VerticalTravel,
        footing: Footing,
    ) -> Option<Met> {
        match (travel, course, footing) {
            (
                VerticalTravel::AtCeiling,
                _,
                Footing::OnSamusFeet | Footing::Turning | Footing::Ball,
            ) => Some(Met::Ceiling),
            (VerticalTravel::AtFloor, Course::InTheAir, Footing::ChangingShape) => {
                self.stand();
                Some(Met::Floor)
            }
            (
                VerticalTravel::AtFloor,
                Course::InTheAir,
                Footing::OnSamusFeet | Footing::Turning | Footing::Ball,
            ) => Some(Met::Floor),
            (VerticalTravel::AtCeiling, _, Footing::ChangingShape)
            | (VerticalTravel::AtFloor, Course::Pulled | Course::BallMoves, _)
            | (VerticalTravel::Clear, Course::InTheAir, _)
            | (VerticalTravel::Clear, Course::Pulled, Footing::Turning) => None,
            (
                VerticalTravel::Clear,
                Course::Pulled,
                Footing::OnSamusFeet | Footing::ChangingShape | Footing::Ball,
            )
            | (VerticalTravel::Clear, Course::BallMoves, _) => Some(Met::NoFloor),
        }
    }

    pub(crate) fn meet_in_moves(&mut self, met: Option<Met>) {
        match met {
            Some(Met::Ceiling) => self.fall_from_rest(),
            Some(Met::NoFloor) => self.walk_off(),
            Some(Met::Wall | Met::WallKick | Met::Floor) | None => {}
        }
    }

    pub(crate) fn contact(
        self,
        met: Met,
        footing: Footing,
        rules: &MovementRules,
    ) -> Option<Contact> {
        match (met, footing) {
            (Met::WallKick, _) => Some(Contact::WallKick),
            (Met::Floor, Footing::OnSamusFeet) => Some(Contact::Land),

            (Met::Floor, Footing::Ball) => self
                .bounce(rules)
                .map(Contact::Bounce)
                .or(Some(Contact::Land)),
            (Met::Floor, Footing::Turning | Footing::ChangingShape)
            | (Met::Wall | Met::NoFloor | Met::Ceiling, _) => None,
        }
    }

    fn first_bounce(self, r: &MovementRules) -> Option<Bounce> {
        if self.speed.pixel() >= r.bounce_threshold {
            Some(r.bounces.first)
        } else {
            None
        }
    }

    fn bounce(self, r: &MovementRules) -> Option<Bounce> {
        match self.bounces {
            Bounces::None => self.first_bounce(r),
            Bounces::Once => Some(r.bounces.second),
            Bounces::Twice => None,
        }
    }

    pub(crate) fn meet(
        &mut self,
        contact: Contact,
        dash: Fixed,
        t: &MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) {
        let r = t.rules;
        let items = t.frame.items.switched_on();
        match contact {
            Contact::WallKick => self.rise(r.rise_speed(r.wall_jump, items, dash)),
            Contact::Hop => {
                self.jump(dash, &t.frame.items, t.rules);
                self.bounces = Bounces::None;
            }
            Contact::Bounce(b) => {
                self.rise(r.bounce - b.slower);
                self.bounces = b.then;
            }
            Contact::Land => self.rest(),
        }
    }

    const fn rest(&mut self) {
        self.stand();
        self.bounces = Bounces::None;
    }

    pub(crate) fn end_bounce(&mut self) {
        if self.bounces != Bounces::None {
            self.rest();
        }
    }
}
