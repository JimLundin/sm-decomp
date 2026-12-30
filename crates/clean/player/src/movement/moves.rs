use crate::appearance::SpinTurn;
use crate::movement::collide::{Moved, Probe, Stop, vertical_heading};
use crate::movement::getaway::{Getaway, displacement};
use crate::movement::knockback::Push;
use crate::movement::refused::Refused;
use crate::movement::rows::{Doing, Footing, Met, Moves, SIDES, Situation};
use crate::movement::rules::MovementRules;
use crate::movement::run::{RunButtonDash, Stride, StrideBasis};
use crate::movement::samus::{Samus, Seat, WallTest};
use crate::movement::tick::MovementTurn;
use crate::movement::touchdown::FloorResponse;
use crate::movement::travel::{DirectionalTravels, TravelDistance, TravelKind, TravelledDistances};
use crate::movement::vertical::{Course, VerticalTravel};
use crate::pose::{Action, Body, Pose};
use types::button::{JUMP, LEFT};
use types::{Buttons, Facing, Fixed, Heading, Parts, Radius, Side, World, ZERO, px};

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
    pub(crate) fn still(samus: Samus) -> Self {
        Self::without_pose_contacts(samus, samus, DirectionalTravels::default())
    }

    const fn without_pose_contacts(
        start: Samus,
        left: Samus,
        travelled: DirectionalTravels,
    ) -> Self {
        Self {
            start,
            met: None,
            floor_stop: None,
            wall_test: WallTest::Neither,
            travelled,
            run_button_dash: RunButtonDash::Unchanged,
            left,
        }
    }
}

#[derive(Clone, Copy)]
struct VerticalMove {
    footing: Footing,
    moves: Moves,
    pull_speed: Fixed,
}

struct HorizontalPlan {
    moves: Moves,
    doing: Doing,
}

struct HorizontalMovement {
    stop: Option<Stop>,
    speed: Fixed,
    dash: RunButtonDash,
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

struct PosedMovement {
    contact: VerticalContact,
    wall_test: WallTest,
    horizontal_stop: Option<Stop>,
    run_button_dash: RunButtonDash,
}

impl PosedMovement {
    const STILL: Self = Self {
        contact: VerticalContact::NONE,
        wall_test: WallTest::Neither,
        horizontal_stop: None,
        run_button_dash: RunButtonDash::Unchanged,
    };
}

fn getaway_heading(by: Fixed, stored: Heading) -> Heading {
    if by == ZERO {
        stored
    } else if by.is_negative() {
        Heading::Left
    } else {
        Heading::Right
    }
}

fn is_getaway_stopped(stop: Option<Stop>, actual: Heading, stored: Heading) -> bool {
    stop == Some(Stop::Enemy) || stop.is_some() && actual == stored
}

impl Samus {
    pub(crate) fn getaway_moves<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        side: Side,
        t: &mut MovementTurn<W, B>,
    ) -> Result<MovesMade, Refused<W::Reason>> {
        let &start: &Self = self;
        let mut travelled = TravelledDistances::fresh();
        self.run.pushed(t.rules);
        self.run.head(side);
        let reduced = t
            .frame
            .getaway_slowdown
            .reduce(self.run.speed + self.run.dash);
        let by = displacement(reduced, side, t.frame.getaway_carry, t.rules.move_limit);
        let stored = side.heading();
        let actual = getaway_heading(by, stored);
        let from = self.bounds(t);
        let terrain = from.axis(actual, by.size(), Probe::Move);
        let enemy = from.axis(stored, by.size(), Probe::Move);
        let moved = t.shove_sideways(terrain, enemy)?;
        self.position = moved.to;
        travelled.record(TravelKind::Walk, actual, moved.accepted);
        self.slope_checks(t)?;
        let falling = if is_getaway_stopped(moved.stop, actual, stored) {
            self.stop_getaway(reduced);
            None
        } else {
            self.getaway.downward_speed()
        };
        if let Some(down) = falling {
            let _ = self.vertical_step(down, &mut travelled, t)?;
        }
        let &left: &Self = self;
        Ok(MovesMade::without_pose_contacts(
            start,
            left,
            travelled.travels,
        ))
    }

    const fn stop_getaway(&mut self, release_speed: Fixed) {
        self.getaway = Getaway::Idle;
        self.getaway_release_speed = Some(release_speed);
        self.run.halt();
        self.run.end_dash();
        self.vertical.stand();
    }

    pub(crate) fn make_moves<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        situation: &Situation,
        t: &mut MovementTurn<W, B>,
    ) -> Result<MovesMade, Refused<W::Reason>> {
        let &start: &Self = self;
        let mut travelled = TravelledDistances::fresh();
        self.vertical.end_rise(situation.doing, t.frame.pad);
        let posed = if self.is_riding_elevator(t.frame) {
            let _ = self.vertical_step(t.rules.elevator_descent, &mut travelled, t)?;
            PosedMovement::STILL
        } else {
            match self.pose.facing {
                Facing::Screen => PosedMovement::STILL,
                Facing::Left | Facing::Right => self.move_as_posed(situation, &mut travelled, t)?,
            }
        };
        let &left: &Self = self;
        self.vertical.meet_in_moves(posed.contact.met);
        let met = if posed.horizontal_stop.is_some() && self.pose.action == Action::Running {
            Some(Met::Wall)
        } else {
            posed.contact.met
        };
        Ok(MovesMade {
            start,
            met,
            floor_stop: posed.contact.floor_stop,
            wall_test: posed.wall_test,
            travelled: travelled.travels,
            run_button_dash: posed.run_button_dash,
            left,
        })
    }

    const fn motion(&self, s: &Situation) -> Moves {
        match (self.knockback.push, s.doing, s.footing) {
            (Some(push), Doing::Recoiling, _) | (Some(push), _, Footing::Ball) => {
                Moves::Pushed(push)
            }
            (Some(_) | None, _, _) => s.moves,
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

    fn move_as_posed<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        s: &Situation,
        travelled: &mut TravelledDistances,
        t: &mut MovementTurn<W, B>,
    ) -> Result<PosedMovement, Refused<W::Reason>> {
        let moves = self.motion(s);
        let plan = HorizontalPlan {
            moves,
            doing: s.doing,
        };
        let horizontal = self.walk_as_posed(plan, travelled, t)?;
        let wall_test = self.near_wall(t)?;
        self.vertical.space_jump(s.doing, self.run.dash, t);
        let contact = match (wall_test, s.doing) {
            (WallTest::Kicked, _) => VerticalContact {
                met: Some(Met::WallKick),
                floor_stop: None,
            },
            (_, Doing::TakingOff) => VerticalContact::NONE,
            (_, _) => self.vertical_move(
                VerticalMove {
                    footing: s.footing,
                    moves,
                    pull_speed: horizontal.speed,
                },
                travelled,
                t,
            )?,
        };
        Ok(PosedMovement {
            contact,
            wall_test,
            horizontal_stop: horizontal.stop,
            run_button_dash: horizontal.dash,
        })
    }

    fn walk_as_posed<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        HorizontalPlan { moves, doing }: HorizontalPlan,
        travelled: &mut TravelledDistances,
        t: &mut MovementTurn<W, B>,
    ) -> Result<HorizontalMovement, Refused<W::Reason>> {
        let dash = self.run.dash_for_moves(moves, t.frame, t.rules);
        let stride = self.run.stride(
            moves,
            StrideBasis {
                facing: self.pose.facing,
                vertical: self.vertical,
            },
            t,
        );
        let speed = self.run.speed + self.run.dash;
        let heading = self.moving_to(moves).heading();
        let by = if stride == Stride::SpeedWithDash {
            speed
        } else {
            self.run.dash
        };
        let stop = if stride == Stride::Nothing {
            None
        } else {
            let from = self.bounds(t);
            let probe = self.horizontal_probe();
            let moved = t.sideways(from.axis(heading, by, probe))?;
            self.position = moved.to;
            travelled.record(TravelKind::Walk, heading, moved.accepted);
            self.finish_walk(moved.stop, stride, doing);
            self.slope_checks(t)?;
            moved.stop
        };
        if matches!(doing, Doing::Standing | Doing::AgainstWall | Doing::Turning) {
            self.run.end_dash();
        }
        Ok(HorizontalMovement { stop, speed, dash })
    }

    fn vertical_move<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        motion: VerticalMove,
        travelled: &mut TravelledDistances,
        t: &mut MovementTurn<W, B>,
    ) -> Result<VerticalContact, Refused<W::Reason>> {
        match motion.moves {
            Moves::Pushed(push) => {
                let by = match push {
                    Push::Down => self.pull(motion.pull_speed, t.rules),
                    Push::Up => self.vertical.speed,
                };
                let stop = self.vertical_step(by, travelled, t)?;
                self.thrown_clear(push, stop, t.rules);
                Ok(VerticalContact::NONE)
            }
            Moves::DropsInPlace => Ok(VerticalContact {
                met: Some(self.drop_after_push(motion.pull_speed, travelled, t)?),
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

    fn thrown_clear(&mut self, push: Push, stop: Option<Stop>, rules: &MovementRules) {
        if push == Push::Up {
            self.vertical.grow(rules);
        } else if stop.is_some() {
            self.vertical.stand();
            self.run.stop();
        }
    }

    fn drop_after_push<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        amount: Fixed,
        travelled: &mut TravelledDistances,
        t: &mut MovementTurn<W, B>,
    ) -> Result<Met, Refused<W::Reason>> {
        self.run.head(Side::of(self.pose.facing));
        let pull_speed = self.getaway_release_speed.unwrap_or(amount);
        let by = self.pull(pull_speed, t.rules);
        Ok(match self.vertical_step(by, travelled, t)? {
            Some(Stop::Flat | Stop::Seats | Stop::Enemy) => Met::Floor,
            None => Met::NoFloor,
        })
    }

    fn pull(&self, amount: Fixed, rules: &MovementRules) -> Fixed {
        if self.seat == Seat::Seated {
            rules.ground_pull
        } else {
            amount + rules.ground_pull
        }
    }

    fn vertical_step<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        by: Fixed,
        travelled: &mut TravelledDistances,
        t: &mut MovementTurn<W, B>,
    ) -> Result<Option<Stop>, Refused<W::Reason>> {
        let moved = self.move_vertical(by, t)?;
        travelled.record(TravelKind::Vertical, vertical_heading(by), moved.accepted);
        self.take_result(&moved);
        Ok(moved.stop)
    }

    const fn finish_walk(&mut self, stop: Option<Stop>, stride: Stride, doing: Doing) {
        match (stop, stride, doing) {
            (Some(_), _, _) | (None, Stride::DashThenHalt, Doing::Ball) => {
                self.run.halt();
                self.run.end_dash();
            }
            (None, Stride::DashThenHalt, _) => self.run.halt(),
            (None, _, _) => {}
        }
    }

    fn slope_checks<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        t: &mut MovementTurn<W, B>,
    ) -> Result<(), Refused<W::Reason>> {
        for edge in [Heading::Down, Heading::Up] {
            let from = self.bounds(t);
            self.seat_on_slope(t.slope_check(from, edge)?);
        }
        Ok(())
    }

    fn seat_on_slope(&mut self, by: Option<types::Px>) {
        if let Some(amount) = by {
            self.place_at_height(self.position.y + px(amount));
            self.seat = Seat::Seated;
        }
    }

    fn near_wall<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        t: &mut MovementTurn<W, B>,
    ) -> Result<WallTest, Refused<W::Reason>> {
        let frame = t.frame;
        let heading = if frame.pad.has_any(LEFT) {
            Heading::Right
        } else {
            Heading::Left
        };
        if self.choices.is_continuing_spin(self.pose) && frame.pad.has_any(SIDES) {
            let from = self.bounds(t);
            let tested = t.sideways(from.axis(heading, t.rules.wall_reach, Probe::NearWall))?;
            self.take_result(&tested);
            Ok(wall_response(tested.stop, frame.spin_turn, frame.pressed))
        } else {
            Ok(WallTest::Neither)
        }
    }

    fn move_vertically<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        motion: VerticalMove,
        travelled: &mut TravelledDistances,
        t: &mut MovementTurn<W, B>,
    ) -> Result<VerticalContact, Refused<W::Reason>> {
        let footing = motion.footing;
        let Some(course) = self.moving_course(footing) else {
            return Ok(VerticalContact::NONE);
        };
        let by = match course {
            Course::Pulled => self.pull(motion.pull_speed, t.rules),
            Course::BallMoves | Course::InTheAir => self.vertical.speed,
        };
        let moved = self.move_vertical(by, t)?;
        let heading = vertical_heading(by);
        if course == Course::Pulled && footing == Footing::ChangingShape && moved.stop.is_none() {
            travelled.record(TravelKind::Vertical, heading, TravelDistance::ZERO);
            Ok(VerticalContact::NONE)
        } else {
            travelled.record(TravelKind::Vertical, heading, moved.accepted);
            self.take_result(&moved);
            let travel = VerticalTravel::of(by, &moved);
            self.grow_unless_pulled(course, t.rules);
            let floor_stop = self.vertical.floor_stop(course, travel, footing);
            Ok(VerticalContact {
                met: self.vertical.end_move(course, travel, footing),
                floor_stop,
            })
        }
    }

    fn grow_unless_pulled(&mut self, course: Course, rules: &MovementRules) {
        if course != Course::Pulled {
            self.vertical.grow(rules);
        }
    }

    fn moving_course(&self, footing: Footing) -> Option<Course> {
        if self.getaway_release_speed.is_some()
            && self.pose.body == Body::Upright
            && self.pose.action == Action::Falling
            && self.vertical.is_on_ground()
            && !self.vertical.has_motion()
        {
            None
        } else {
            Some(self.vertical.course(footing))
        }
    }

    fn move_vertical<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        by: Fixed,
        t: &mut MovementTurn<W, B>,
    ) -> Result<Moved, Refused<W::Reason>> {
        let from = self.bounds(t);
        let moved = t.probe_vertical(from.vertical(by, Probe::Move))?;
        if by != ZERO && moved.stop != Some(Stop::Enemy) {
            self.seat = Seat::Unseated;
        }
        Ok(moved)
    }
}

const fn wall_response(stop: Option<Stop>, spin: SpinTurn, pressed: Buttons) -> WallTest {
    match (stop, spin) {
        (None, _) => WallTest::Neither,
        (Some(_), SpinTurn::NotFarEnough) => WallTest::Readied,
        (Some(_), SpinTurn::FarEnough) => {
            if pressed.has_any(JUMP) {
                WallTest::Kicked
            } else {
                WallTest::Neither
            }
        }
    }
}
