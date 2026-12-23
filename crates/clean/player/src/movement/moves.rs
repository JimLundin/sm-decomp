use crate::appearance::SpinTurn;
use crate::movement::collide::{Moved, Probe, Stop, vertical_heading};
use crate::movement::getaway::{Getaway, displacement};
use crate::movement::knockback::Push;
use crate::movement::refused::Asked;
use crate::movement::rows::{Doing, Footing, Met, Moves, SIDES, Situation};
use crate::movement::run::{Dashing, RunButtonDash, Stride};
use crate::movement::samus::{Samus, Seat, WallTest};
use crate::movement::tick::MovementTurn;
use crate::movement::touchdown::FloorResponse;
use crate::movement::travel::{DirectionalTravels, TravelDistance, TravelledDistances};
use crate::movement::vertical::{Course, VerticalTravel};
use crate::pose::{Action, Body};
use types::button::{JUMP, LEFT};
use types::{Facing, Fixed, Heading, Parts, Side, World, ZERO, px};

pub(crate) struct MovesMade {
    pub start: Samus,
    pub met: Option<Met>,
    pub floor_stop: Option<FloorResponse>,
    pub wall_test: WallTest,
    pub travelled: DirectionalTravels,
    pub run_button_dash: RunButtonDash,
    pub left: Samus,
}

impl MovesMade {
    pub(crate) fn still(her: Samus) -> Self {
        Self {
            start: her,
            met: None,
            floor_stop: None,
            wall_test: WallTest::Neither,
            travelled: TravelledDistances::fresh().travels,
            run_button_dash: RunButtonDash::Unchanged,
            left: her,
        }
    }
}

#[derive(Clone, Copy)]
struct Walking {
    stride: Stride,
    doing: Doing,
    to: Side,
    speed: Fixed,
}

#[derive(Clone, Copy)]
struct VerticalMove {
    footing: Footing,
    moves: Moves,
    pull_speed: Fixed,
}

struct VerticalContact {
    met: Option<Met>,
    floor_stop: Option<FloorResponse>,
}

impl VerticalContact {
    const NONE: Self = Self {
        met: None,
        floor_stop: None,
    };
}

impl Samus {
    pub(crate) fn getaway_moves<W: World>(
        &mut self,
        side: Side,
        t: &mut MovementTurn<W>,
    ) -> Asked<MovesMade, W> {
        let mut made = MovesMade::still(*self);
        self.run.pushed(t.rules);
        self.run.way = side;
        let reduced = t
            .frame
            .getaway_slowdown
            .reduce(self.run.speed + self.run.dash);
        let by = displacement(reduced, side, t.frame.getaway_carry, t.rules.move_limit);
        let stored = side.heading();
        let actual = if by == ZERO {
            stored
        } else if by.negative() {
            Heading::Left
        } else {
            Heading::Right
        };
        let from = self.bounds(t);
        let terrain = from.axis(actual, by.size(), Probe::Move);
        let enemy = from.axis(stored, by.size(), Probe::Move);
        let moved = t.shove_sideways(terrain, enemy)?;
        self.position = moved.to;
        made.travelled[actual] = moved.accepted;
        self.slope_checks(t)?;
        if moved.stop == Some(Stop::Enemy) || moved.stop.is_some() && actual == stored {
            self.getaway = Getaway::Idle;
            self.getaway_release_speed = Some(reduced);
            self.run.halt();
            self.run.dashing = Dashing::Off;
            self.vertical.stand();
        } else if let Some(down) = self.getaway.downward_speed() {
            let _ = self.vertical_step(down, &mut made.travelled, t)?;
        }
        made.left = *self;
        Ok(made)
    }

    pub(crate) fn make_moves<W: World>(
        &mut self,
        situation: &Situation,
        t: &mut MovementTurn<W>,
    ) -> Asked<MovesMade, W> {
        let mut made = MovesMade::still(*self);
        self.vertical.end_rise(situation.doing, t.frame.pad);
        let stop = if self.rides_the_elevator(t.frame) {
            self.ride_down(&mut made, t)?;
            None
        } else if self.pose.facing == Facing::Screen {
            None
        } else {
            self.move_as_posed(situation, &mut made, t)?
        };
        made.left = *self;
        self.vertical.meet_in_moves(made.met);
        if stop.is_some() && self.pose.action == Action::Running {
            made.met = Some(Met::Wall);
        }
        Ok(made)
    }

    fn motion(&self, s: &Situation) -> Moves {
        let takes_the_push = s.doing == Doing::Recoiling || s.footing == Footing::Ball;
        match self.knockback.push {
            Some(push) if takes_the_push => Moves::Pushed(push),
            Some(_) | None => s.moves,
        }
    }

    fn moving_to(&self, moves: Moves) -> Side {
        match moves {
            Moves::Pushed(_) => self.knockback.side,
            Moves::Leap => Side::of(self.pose.facing.back()),
            Moves::Build(..)
            | Moves::HaltsAfterDash
            | Moves::Rest
            | Moves::TakeOff
            | Moves::DashKeepingSpeeds
            | Moves::DropsInPlace => self.run.moving(self.pose.facing),
        }
    }

    fn move_as_posed<W: World>(
        &mut self,
        s: &Situation,
        made: &mut MovesMade,
        t: &mut MovementTurn<W>,
    ) -> Asked<Option<Stop>, W> {
        let moves = self.motion(s);
        made.run_button_dash = self.run.dash_for_moves(moves, t);
        let stride = self.run.stride(moves, (self.pose.facing, self.vertical), t);
        let speed = self.run.speed + self.run.dash;
        let walk = Walking {
            stride,
            doing: s.doing,
            to: self.moving_to(moves),
            speed,
        };
        let stop = if stride == Stride::Nothing {
            None
        } else {
            self.walk(walk, &mut made.travelled, t)?
        };
        if matches!(
            s.doing,
            Doing::Standing | Doing::AgainstWall | Doing::Turning
        ) {
            self.run.dashing = Dashing::Off;
        }
        made.wall_test = self.near_wall(t)?;
        self.vertical.space_jump(s.doing, self.run.dash, t);
        if made.wall_test == WallTest::Kicked {
            made.met = Some(Met::WallKick);
        } else if s.doing != Doing::TakingOff {
            let VerticalContact { met, floor_stop } = self.vertical_move(
                VerticalMove {
                    footing: s.footing,
                    moves,
                    pull_speed: speed,
                },
                &mut made.travelled,
                t,
            )?;
            made.met = met;
            made.floor_stop = floor_stop;
        }
        Ok(stop)
    }

    fn vertical_move<W: World>(
        &mut self,
        motion: VerticalMove,
        travelled: &mut DirectionalTravels,
        t: &mut MovementTurn<W>,
    ) -> Asked<VerticalContact, W> {
        match motion.moves {
            Moves::Pushed(push) => {
                let by = match push {
                    Push::Down => self.pull(motion.pull_speed, t),
                    Push::Up => self.vertical.speed,
                };
                let stop = self.vertical_step(by, travelled, t)?;
                self.thrown_clear(push, stop, t.rules);
                Ok(VerticalContact::NONE)
            }
            Moves::DropsInPlace => Ok(VerticalContact {
                met: Some(self.drop_after_the_push(motion.pull_speed, travelled, t)?),
                floor_stop: None,
            }),
            Moves::Leap => {
                self.vertical.leap();
                self.move_vertically(motion, travelled, t)
            }
            Moves::Build(..)
            | Moves::HaltsAfterDash
            | Moves::Rest
            | Moves::TakeOff
            | Moves::DashKeepingSpeeds => self.move_vertically(motion, travelled, t),
        }
    }

    fn thrown_clear(
        &mut self,
        push: Push,
        stop: Option<Stop>,
        rules: &crate::movement::rules::MovementRules,
    ) {
        if push == Push::Up {
            self.vertical.grow(rules);
        } else if stop.is_some() {
            self.vertical.stand();
            self.run.stop();
        }
    }

    fn drop_after_the_push<W: World>(
        &mut self,
        amount: Fixed,
        travelled: &mut DirectionalTravels,
        t: &mut MovementTurn<W>,
    ) -> Asked<Met, W> {
        self.run.way = Side::of(self.pose.facing);
        let pull_speed = self.getaway_release_speed.unwrap_or(amount);
        let by = self.pull(pull_speed, t);
        Ok(if self.vertical_step(by, travelled, t)?.is_some() {
            Met::Floor
        } else {
            Met::NoFloor
        })
    }

    fn pull(&self, amount: Fixed, t: &MovementTurn<impl World>) -> Fixed {
        if self.seat == Seat::Seated {
            t.rules.ground_pull
        } else {
            amount + t.rules.ground_pull
        }
    }

    fn vertical_step<W: World>(
        &mut self,
        by: Fixed,
        travelled: &mut DirectionalTravels,
        t: &mut MovementTurn<W>,
    ) -> Asked<Option<Stop>, W> {
        let moved = self.move_up_or_down(by, t)?;
        travelled[vertical_heading(by)] = moved.accepted;
        self.take_result(&moved);
        Ok(moved.stop)
    }

    fn walk<W: World>(
        &mut self,
        walk: Walking,
        travelled: &mut DirectionalTravels,
        t: &mut MovementTurn<W>,
    ) -> Asked<Option<Stop>, W> {
        let by = if walk.stride == Stride::SpeedAndDash {
            walk.speed
        } else {
            self.run.dash
        };
        let heading = walk.to.heading();
        let (from, probe) = (self.bounds(t), self.horizontal_probe());
        let moved = t.sideways(from.axis(heading, by, probe))?;
        self.position = moved.to;
        travelled[heading] = moved.accepted;
        let stopped = moved.stop.is_some();
        let halted = stopped || walk.stride == Stride::DashThenHalt;
        if halted {
            self.run.halt();
        }
        if stopped || walk.doing == Doing::Ball && halted {
            self.run.dashing = Dashing::Off;
        }
        self.slope_checks(t)?;
        Ok(moved.stop)
    }

    fn slope_checks<W: World>(&mut self, t: &mut MovementTurn<W>) -> Asked<(), W> {
        for edge in [Heading::Down, Heading::Up] {
            let from = self.bounds(t);
            self.seat_on_slope(t.slope_check(from, edge)?);
        }
        Ok(())
    }

    fn seat_on_slope(&mut self, by: Option<types::Px>) {
        if let Some(amount) = by {
            self.position.y += px(amount);
            self.seat = Seat::Seated;
        }
    }

    fn near_wall<W: World>(&mut self, t: &mut MovementTurn<W>) -> Asked<WallTest, W> {
        let (pad, frame) = (t.frame.pad, t.frame);
        if !self.choices.carried_on(self.pose) || !pad.any(SIDES) {
            return Ok(WallTest::Neither);
        }
        let heading = if pad.any(LEFT) {
            Heading::Right
        } else {
            Heading::Left
        };
        let (from, reach) = (self.bounds(t), t.rules.wall_reach);
        let tested = t.sideways(from.axis(heading, reach, Probe::NearWall))?;
        self.take_result(&tested);
        Ok(match tested.stop {
            Some(_) if frame.spin_turn == SpinTurn::NotFarEnough => WallTest::Readied,
            Some(_) if frame.pressed.any(JUMP) => WallTest::Kicked,
            Some(_) | None => WallTest::Neither,
        })
    }

    fn move_vertically<W: World>(
        &mut self,
        motion: VerticalMove,
        travelled: &mut DirectionalTravels,
        t: &mut MovementTurn<W>,
    ) -> Asked<VerticalContact, W> {
        let footing = motion.footing;
        if self.getaway_release_speed.is_some()
            && self.pose.body == Body::Upright
            && self.pose.action == Action::Falling
            && self.vertical.on_ground()
            && !self.vertical.has_motion()
        {
            return Ok(VerticalContact::NONE);
        }
        let course = self.vertical.course(footing);
        let by = match course {
            Course::Pulled => self.pull(motion.pull_speed, t),
            Course::BallMovesByIt | Course::InTheAir => self.vertical.speed,
        };
        let moved = self.move_up_or_down(by, t)?;
        let stays =
            course == Course::Pulled && footing == Footing::ChangingShape && moved.stop.is_none();
        if stays {
            travelled[vertical_heading(by)] = TravelDistance::ZERO;
            return Ok(VerticalContact::NONE);
        }
        travelled[vertical_heading(by)] = moved.accepted;
        self.take_result(&moved);
        let travel = VerticalTravel::of(by, &moved);
        if course != Course::Pulled {
            self.vertical.grow(t.rules);
        }
        let floor_stop = self.vertical.floor_stop(course, travel, footing);
        Ok(VerticalContact {
            met: self.vertical.end_move(course, travel, footing),
            floor_stop,
        })
    }

    fn ride_down<W: World>(
        &mut self,
        made: &mut MovesMade,
        t: &mut MovementTurn<W>,
    ) -> Asked<(), W> {
        let descent = t.rules.elevator_descent;
        let moved = self.move_up_or_down(descent, t)?;
        made.travelled[vertical_heading(descent)] = moved.accepted;
        self.take_result(&moved);
        Ok(())
    }

    fn move_up_or_down<W: World>(&mut self, by: Fixed, t: &mut MovementTurn<W>) -> Asked<Moved, W> {
        let from = self.bounds(t);
        let moved = t.up_or_down(from.vertical(by, Probe::Move))?;
        if by != ZERO && moved.stop != Some(Stop::Enemy) {
            self.seat = Seat::Unseated;
        }
        Ok(moved)
    }
}
