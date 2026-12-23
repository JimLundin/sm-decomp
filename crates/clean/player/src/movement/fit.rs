use crate::movement::collide::{Axis, Bounds, Probe};
use crate::movement::refused::Asked;
use crate::movement::samus::Samus;
use crate::movement::tick::MovementTurn;
use crate::pose::{Action, Aim, Body, Gun, Legs, Pose};
use core::num::Wrapping;
use types::{Facing, Px, World, px};

pub(crate) const fn crouched(facing: Facing) -> Pose {
    Pose {
        body: Body::Crouched,
        action: Action::Still,
        facing,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fitted {
    Taken,
    Pushed,
    Refused,
    Crouched { rise: Px },
}

impl Fitted {
    #[must_use]
    pub(crate) fn has_shifted(self) -> bool {
        match self {
            Self::Pushed => true,
            Self::Crouched { rise } => rise != Wrapping(0),
            Self::Taken | Self::Refused => false,
        }
    }

    #[must_use]
    pub(crate) const fn has_accepted_pose(self) -> bool {
        matches!(self, Self::Taken | Self::Pushed)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Rooms {
    above: Option<Px>,
    below: Option<Px>,
}

impl Rooms {
    fn or(self, other: Self) -> Self {
        Self {
            above: self.above.or(other.above),
            below: self.below.or(other.below),
        }
    }

    fn clearance(self, growth: Px) -> Clearance {
        match (self.above, self.below) {
            (Some(room), None) => Clearance::Shifts(growth - room),
            (None, Some(room)) => Clearance::Shifts(room - growth),
            (Some(_), Some(_)) => Clearance::Blocked,
            (None, None) => Clearance::Clear,
        }
    }
}

#[derive(Clone, Copy)]
enum Clearance {
    Clear,
    Shifts(Px),
    Blocked,
}

impl Samus {
    pub(crate) fn fit<W: World>(
        &mut self,
        chosen: Pose,
        t: &mut MovementTurn<W>,
    ) -> Asked<Fitted, W> {
        let old = t.radius(self.pose);
        let new = t.radius(chosen);
        if new.y <= old.y {
            return Ok(Fitted::Taken);
        }
        let growth = new.y - old.y;
        let enemies = self.rooms(growth, Probe::Enemies, t)?;
        if let Clearance::Shifts(far) = enemies.clearance(growth)
            && self
                .look(
                    Bounds {
                        at: self.position,
                        r: t.radius(chosen),
                    }
                    .vertical(px(far), Probe::Enemies),
                    t,
                )?
                .is_some()
        {
            return Ok(Fitted::Refused);
        }
        let blocks = self.rooms(growth, Probe::Blocks, t)?;
        if let Clearance::Shifts(far) = blocks.clearance(growth)
            && self
                .look(self.bounds(t).vertical(px(far), Probe::Blocks), t)?
                .is_some()
        {
            return Ok(Fitted::Refused);
        }
        Ok(self.settle(blocks.or(enemies).clearance(growth), old.y, t))
    }

    fn rooms<W: World>(
        &mut self,
        growth: Px,
        probe: Probe,
        t: &mut MovementTurn<W>,
    ) -> Asked<Rooms, W> {
        let above = self.look(self.bounds(t).vertical(px(-growth), probe), t)?;
        let below = self.look(self.bounds(t).vertical(px(growth), probe), t)?;
        Ok(Rooms { above, below })
    }

    fn look<W: World>(&mut self, axis: Axis, t: &mut MovementTurn<W>) -> Asked<Option<Px>, W> {
        let looked = t.probe_vertical(axis)?;
        self.take_result(&looked);
        Ok(looked.stop.map(|_| looked.gone))
    }

    fn settle(
        &mut self,
        clearance: Clearance,
        old_height: Px,
        t: &mut MovementTurn<impl World>,
    ) -> Fitted {
        match clearance {
            Clearance::Clear => return Fitted::Taken,
            Clearance::Shifts(push) => {
                self.position.y += px(push);
                return Fitted::Pushed;
            }
            Clearance::Blocked => {}
        }
        if old_height < t.rules.small_body {
            return Fitted::Refused;
        }
        let crouch = t.radius(crouched(self.pose.facing));
        let rise = crouch.y.max(old_height) - old_height;
        self.position.y -= px(rise);
        Fitted::Crouched { rise }
    }
}
