use crate::movement::collide::{Axis, Bounds, Probe};
use crate::movement::refused::Refused;
use crate::movement::samus::Samus;
use crate::movement::tick::MovementTurn;
use crate::pose::{Action, Aim, Body, Gun, Legs, Pose};
use types::{Facing, Px, Radius, World, px};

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
    pub(crate) fn fit<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        chosen: Pose,
        t: &mut MovementTurn<W, B>,
    ) -> Result<Fitted, Refused<W::Reason>> {
        let old = t.radius(self.pose);
        let new = t.radius(chosen);
        let Some(growth) = growth(old.y, new.y) else {
            return Ok(Fitted::Taken);
        };
        let enemies = self.rooms(growth, Probe::Enemies, t)?;
        let enemy_stop = match enemies.clearance(growth) {
            Clearance::Shifts(far) => self.look(
                Bounds {
                    at: self.position,
                    r: t.radius(chosen),
                }
                .vertical(px(far), Probe::Enemies),
                t,
            )?,
            Clearance::Clear | Clearance::Blocked => None,
        };
        if enemy_stop.is_some() {
            return Ok(Fitted::Refused);
        }
        let blocks = self.rooms(growth, Probe::Blocks, t)?;
        let block_stop = match blocks.clearance(growth) {
            Clearance::Shifts(far) => {
                self.look(self.bounds(t).vertical(px(far), Probe::Blocks), t)?
            }
            Clearance::Clear | Clearance::Blocked => None,
        };
        match block_stop {
            Some(_) => Ok(Fitted::Refused),
            None => Ok(self.settle(blocks.or(enemies).clearance(growth), old.y, t)),
        }
    }

    fn rooms<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        growth: Px,
        probe: Probe,
        t: &mut MovementTurn<W, B>,
    ) -> Result<Rooms, Refused<W::Reason>> {
        let above = self.look(self.bounds(t).vertical(px(-growth), probe), t)?;
        let below = self.look(self.bounds(t).vertical(px(growth), probe), t)?;
        Ok(Rooms { above, below })
    }

    fn look<W: World, B: FnMut(Pose) -> Radius>(
        &mut self,
        axis: Axis,
        t: &mut MovementTurn<W, B>,
    ) -> Result<Option<Px>, Refused<W::Reason>> {
        let looked = t.probe_vertical(axis)?;
        self.take_result(&looked);
        Ok(looked.stop.map(|_| looked.gone))
    }

    fn settle(
        &mut self,
        clearance: Clearance,
        old_height: Px,
        t: &mut MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) -> Fitted {
        match clearance {
            Clearance::Clear => Fitted::Taken,
            Clearance::Shifts(push) => {
                self.place_at_height(self.position.y + px(push));
                Fitted::Pushed
            }
            Clearance::Blocked => self.crouch_fit(old_height, t),
        }
    }

    fn crouch_fit(
        &mut self,
        old_height: Px,
        t: &mut MovementTurn<impl World, impl FnMut(Pose) -> Radius>,
    ) -> Fitted {
        if old_height < t.rules.small_body {
            Fitted::Refused
        } else {
            let crouch = t.radius(crouched(self.pose.facing));
            let rise = crouch.y.max(old_height) - old_height;
            self.place_at_height(self.position.y - px(rise));
            Fitted::Crouched { rise }
        }
    }
}

fn growth(old: Px, new: Px) -> Option<Px> {
    if new <= old { None } else { Some(new - old) }
}
