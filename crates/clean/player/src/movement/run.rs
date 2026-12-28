use crate::movement::rows::{Drift, FORWARD, Moves, SIDES, seen};
use crate::movement::rules::{Gait, Limits, MovementRules};
use crate::movement::tick::{MovementFrame, MovementTurn};
use crate::movement::vertical::{Contact, Vertical};
use types::button::RUN;
use types::{Buttons, Facing, Fixed, Parts, Side, World, ZERO, is_part_below};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Skid {
    NoSkid,
    Skidding,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Carry {
    FollowsPad,
    CarriesOn,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Dashing {
    Off,
    On,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stride {
    Nothing,
    DashAlone,
    DashThenHalt,
    SpeedAndDash,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunButtonDash {
    Unchanged,
    Gained,
}

#[derive(Clone, Copy)]
enum SpeedGain {
    WithinLimit,
    Capped,
}

pub(crate) fn can_build_dash(gait: Gait, pad: Buttons) -> bool {
    gait == Gait::Running && pad.any(RUN)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Run {
    pub speed: Fixed,
    pub way: Side,
    pub carry: Carry,
    pub dash: Fixed,
    pub dashing: Dashing,
}

impl Run {
    pub(crate) const fn halt(&mut self) {
        self.stop();
        self.dash = ZERO;
    }

    pub(crate) const fn stop(&mut self) {
        self.speed = ZERO;
        self.carry = Carry::FollowsPad;
    }

    pub(crate) fn skid(&self, facing: Facing) -> Skid {
        if self.carry == Carry::CarriesOn && self.way != Side::of(facing) {
            Skid::Skidding
        } else {
            Skid::NoSkid
        }
    }

    fn join_dash(&mut self) {
        self.speed += self.dash;
        self.dash = ZERO;
        self.carry = Carry::CarriesOn;
    }

    pub(crate) fn turn_round(&mut self, facing: Facing) {
        self.way = Side::of(facing.back());
        self.join_dash();
    }

    pub(crate) const fn end_skid(&mut self, facing: Facing) {
        self.carry = Carry::FollowsPad;
        self.way = Side::of(facing);
    }

    pub(crate) const fn end_dash(&mut self) {
        self.dashing = Dashing::Off;
    }

    pub(crate) const fn drop_dash(&mut self) {
        self.dash = ZERO;
    }

    pub(crate) const fn head(&mut self, way: Side) {
        self.way = way;
    }

    pub(crate) const fn follow_the_pad(&mut self) {
        self.carry = Carry::FollowsPad;
    }

    pub(crate) fn as_running(&mut self, start: Fixed) {
        if start == ZERO || self.speed == ZERO {
            self.carry = Carry::FollowsPad;
        } else {
            self.join_dash();
        }
    }

    pub(crate) const fn meet(&mut self, contact: Contact) {
        match contact {
            Contact::WallKick | Contact::Land => self.stop(),
            Contact::Hop | Contact::Bounce(_) => {}
        }
    }

    pub(crate) fn launch(&mut self, facing: Facing) {
        self.carry = Carry::FollowsPad;
        if self.dash != ZERO {
            self.way = Side::of(facing);
            self.carry = Carry::CarriesOn;
        }
    }

    pub(crate) fn moving(&self, facing: Facing) -> Side {
        if self.speed == ZERO && self.carry == Carry::FollowsPad {
            Side::of(facing)
        } else {
            self.way
        }
    }

    pub(crate) fn dash_for_moves(
        &mut self,
        moves: Moves,
        frame: &MovementFrame,
        rules: &MovementRules,
    ) -> RunButtonDash {
        match moves {
            Moves::Build(run) if can_build_dash(run.gait, frame.pad) => {
                self.dashing = Dashing::On;
                self.grow_dash(rules.dash_cap.of(frame.items.switched_on()), rules);
                RunButtonDash::Gained
            }
            Moves::Build(..) | Moves::Leap => {
                self.lose_dash();
                RunButtonDash::Unchanged
            }
            Moves::HaltsAfterDash
            | Moves::Rest
            | Moves::TakeOff
            | Moves::DashKeepingSpeeds
            | Moves::Pushed(_)
            | Moves::DropsInPlace => RunButtonDash::Unchanged,
        }
    }

    pub(crate) fn stride(
        &mut self,
        moves: Moves,
        (facing, vertical): (Facing, Vertical),
        t: &MovementTurn<impl World>,
    ) -> Stride {
        match moves {
            Moves::Build(run) => self.drift(run, facing, t),
            Moves::Rest if self.carry == Carry::CarriesOn => self.brake(Drift::Ground, facing, t),
            Moves::Rest if vertical.has_motion() => Stride::DashAlone,
            Moves::Rest | Moves::HaltsAfterDash => Stride::DashThenHalt,
            Moves::TakeOff => {
                self.lose_dash();
                self.carry = Carry::FollowsPad;
                Stride::DashAlone
            }
            Moves::DashKeepingSpeeds => Stride::DashAlone,
            Moves::Pushed(_) => {
                self.pushed(t.rules);
                Stride::SpeedAndDash
            }
            Moves::DropsInPlace => Stride::Nothing,
            Moves::Leap => self.leap(t.frame.pad, t.rules),
        }
    }

    pub(crate) fn pushed(&mut self, r: &MovementRules) {
        if self.carry == Carry::CarriesOn {
            self.speed -= self.speed.min(r.push_brake);
        } else {
            let _ = self.gain(r.push, r);
        }
    }

    fn leap(&mut self, pad: Buttons, rules: &MovementRules) -> Stride {
        if pad.any(SIDES) {
            let _ = self.gain(rules.leap, rules);
            Stride::SpeedAndDash
        } else {
            self.speed = ZERO;
            Stride::Nothing
        }
    }

    fn drift(
        &mut self,
        running: super::rows::BuildSpeed,
        facing: Facing,
        t: &MovementTurn<impl World>,
    ) -> Stride {
        let super::rows::BuildSpeed { gait, drift } = running;
        let rules = t.rules;
        let pad = t.frame.pad;
        let ahead = Side::of(facing);
        if self.carry == Carry::CarriesOn
            && (drift == Drift::Ground || self.way != ahead && drift != Drift::WallJump)
        {
            return self.brake(drift, facing, t);
        }
        let let_go = self.carry != Carry::CarriesOn && !pad.any(SIDES);
        if let_go && drift == Drift::Air {
            self.speed = ZERO;
            return Stride::Nothing;
        }
        if let_go && drift == Drift::BallAir {
            return Stride::DashThenHalt;
        }
        let topped = self.gain(rules.limits(gait), rules);
        self.way = ahead;
        match drift {
            Drift::Spin => self.spin_drift(topped, facing, pad),
            Drift::WallJump => {
                self.carry = Carry::CarriesOn;
                Stride::SpeedAndDash
            }
            Drift::Ground | Drift::Air | Drift::BallAir => Stride::SpeedAndDash,
        }
    }

    const fn spin_drift(&mut self, topped: SpeedGain, facing: Facing, pad: Buttons) -> Stride {
        if matches!(topped, SpeedGain::Capped) || seen(pad, facing).any(FORWARD) {
            self.way = Side::of(facing);
            self.carry = Carry::CarriesOn;
            Stride::SpeedAndDash
        } else {
            self.stop();
            Stride::DashAlone
        }
    }

    fn gain(&mut self, limits: Limits, r: &MovementRules) -> SpeedGain {
        let sum = self.speed + limits.step;
        self.speed = r.cap(sum, limits.top);
        if self.speed == sum {
            SpeedGain::WithinLimit
        } else {
            SpeedGain::Capped
        }
    }

    fn brake(&mut self, drift: Drift, facing: Facing, t: &MovementTurn<impl World>) -> Stride {
        if self.speed >= t.rules.brake {
            self.speed -= t.rules.brake;
            Stride::SpeedAndDash
        } else {
            self.speed = ZERO;
            self.braked_to_rest(drift, facing, t.frame.pad)
        }
    }

    const fn braked_to_rest(&mut self, drift: Drift, facing: Facing, pad: Buttons) -> Stride {
        if matches!(drift, Drift::Spin) {
            self.spin_drift(SpeedGain::WithinLimit, facing, pad)
        } else {
            self.carry = Carry::FollowsPad;
            Stride::SpeedAndDash
        }
    }

    fn grow_dash(&mut self, cap: Fixed, r: &MovementRules) {
        let ((p, s), (cp, cs)) = (self.dash.words(), cap.words());
        self.dash = if is_part_below(p, cp) || is_part_below(s, cs) {
            self.dash + r.dash_gain
        } else {
            cap
        };
    }

    fn lose_dash(&mut self) {
        if self.dashing == Dashing::Off {
            self.dash = ZERO;
        }
    }
}
