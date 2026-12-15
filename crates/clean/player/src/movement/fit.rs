use crate::movement::collide::{Bounds, Probe};
use crate::movement::refused::Asked;
use crate::movement::samus::Samus;
use crate::movement::tick::Tick;
use crate::pose::{Action, Aim, Gun, Legs, Pose};
use core::num::Wrapping;
use types::{Body, Facing, Px, Radius, World, px};

pub const fn crouched(facing: Facing) -> Pose {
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
pub enum Fitted {
    Taken,
    Pushed,
    Refused,
    Crouched { rise: Px },
}

impl Fitted {
    #[must_use]
    pub fn moved(self) -> bool {
        match self {
            Self::Pushed => true,
            Self::Crouched { rise } => rise != Wrapping(0),
            Self::Taken | Self::Refused => false,
        }
    }

    #[must_use]
    pub const fn takes_the_change(self) -> bool {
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

    fn one_sided(self, growth: Px) -> Option<Px> {
        match (self.above, self.below) {
            (Some(room), None) => Some(growth - room),
            (None, Some(room)) => Some(room - growth),
            (Some(_), Some(_)) | (None, None) => None,
        }
    }
}

impl Samus {
    pub(crate) fn fit<W: World>(&mut self, chosen: Pose, t: &mut Tick<W>) -> Asked<Fitted, W> {
        let (old, new) = (t.radius(self.pose), t.radius(chosen));
        if new.y <= old.y {
            return Ok(Fitted::Taken);
        }
        let growth = new.y - old.y;
        let enemies = self.rooms(growth, Probe::Enemies, t)?;
        if self.far_side_blocked(enemies, growth, chosen, Probe::Enemies, t)? {
            return Ok(Fitted::Refused);
        }
        let blocks = self.rooms(growth, Probe::Blocks, t)?;
        if self.far_side_blocked(blocks, growth, self.pose, Probe::Blocks, t)? {
            return Ok(Fitted::Refused);
        }
        Ok(self.settle(blocks.or(enemies), growth, old, t))
    }

    fn rooms<W: World>(&mut self, growth: Px, probe: Probe, t: &mut Tick<W>) -> Asked<Rooms, W> {
        let above = self.look(-growth, self.pose, probe, t)?;
        let below = self.look(growth, self.pose, probe, t)?;
        Ok(Rooms { above, below })
    }

    fn far_side_blocked<W: World>(
        &mut self,
        rooms: Rooms,
        growth: Px,
        pose: Pose,
        probe: Probe,
        t: &mut Tick<W>,
    ) -> Asked<bool, W> {
        let Some(far) = rooms.one_sided(growth) else {
            return Ok(false);
        };
        Ok(self.look(far, pose, probe, t)?.is_some())
    }

    fn look<W: World>(
        &mut self,
        by: Px,
        pose: Pose,
        probe: Probe,
        t: &mut Tick<W>,
    ) -> Asked<Option<Px>, W> {
        let from = Bounds {
            at: self.position,
            r: t.radius(pose),
        };
        let looked = t.up_or_down(from, px(by), probe)?;
        self.take_result(&looked);
        Ok(looked.stop.map(|_| looked.gone))
    }

    fn settle(
        &mut self,
        found: Rooms,
        growth: Px,
        old: Radius,
        t: &mut Tick<impl World>,
    ) -> Fitted {
        if let Some(push) = found.one_sided(growth) {
            self.position.y += px(push);
            return Fitted::Pushed;
        }
        if matches!((found.above, found.below), (None, _) | (_, None)) {
            return Fitted::Taken;
        }
        if old.y < t.rules.small_body {
            return Fitted::Refused;
        }
        let crouch = t.radius(crouched(self.pose.facing));
        let rise = crouch.y.max(old.y) - old.y;
        self.position.y -= px(rise);
        Fitted::Crouched { rise }
    }
}
