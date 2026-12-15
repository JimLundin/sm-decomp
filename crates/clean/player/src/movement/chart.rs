pub mod table;
#[cfg(test)]
mod tests;

use crate::movement::rows::{Effect, Met, Row, Situation, Test, seen};
use crate::movement::rules::Lowers;
use crate::movement::situation::{UnknownPose, classify};
use crate::pose::{Action, Aim, ClipEnd, Pose};
use types::{Buttons, Fixed, Item, Set, Side, ZERO};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum PoseSupport {
    Grounded,
    Airborne,
}

types::stored_choice!(PoseSupport, false => Grounded, true => Airborne);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Moment {
    pub pad: Buttons,
    pub pressed: Buttons,
    pub items: Set<Item>,
    pub animation_ends: Option<ClipEnd>,
    pub speed: Fixed,
    #[serde(rename = "airborne")]
    pub support: PoseSupport,
    pub met: Option<Met>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AimStep {
    KeepsPlace,
    StepsForward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum AnimationHandover {
    NoHandover,
    HandedOver,
}

types::stored_choice!(AnimationHandover, false => NoHandover, true => HandedOver);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub pose: Pose,
    pub effects: &'static [Effect],
    pub aim_step: AimStep,
    pub lower: Option<Lowers>,
    pub handed_over: AnimationHandover,
    pub decided_by: Decider,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decider {
    AnimationEnd,
    MovesMet,
    PadRow,
    LastRow,
    GetawayCandidate,
    Nothing,
}

impl Choice {
    #[must_use]
    pub fn chooses_anew(&self, had: Pose) -> bool {
        self.pose != had
            || matches!(
                self.decided_by,
                Decider::LastRow | Decider::MovesMet | Decider::GetawayCandidate
            )
    }

    #[must_use]
    pub const fn instead(pose: Pose) -> Self {
        Self {
            pose,
            effects: &[],
            aim_step: AimStep::KeepsPlace,
            lower: None,
            handed_over: AnimationHandover::NoHandover,
            decided_by: Decider::Nothing,
        }
    }

    #[must_use]
    pub fn blocked(self) -> Self {
        if self.pose.action == Action::Running {
            Self::instead(table::STEP_BLOCKED.pose_from(self.pose, None))
        } else {
            self
        }
    }
}

fn gives_way(end: ClipEnd, pad_chart: Pose) -> bool {
    let jumps = matches!(
        (pad_chart.action, pad_chart.aim),
        (Action::TakingOff, Aim::Forward)
    ) || pad_chart.action == Action::Spinning;
    end == ClipEnd::EndUnlessJump && jumps
}

fn rank(row: &Row) -> (bool, usize) {
    let needs = row.needs.iter();
    (
        needs.clone().any(|t| matches!(t, Test::Pressed(_))),
        needs
            .filter(|t| matches!(t, Test::Held(_) | Test::Pressed(_)))
            .count(),
    )
}

impl Moment {
    pub fn next_pose(&self, pose: Pose) -> Result<Pose, UnknownPose> {
        Ok(self.choose(pose, classify(pose)?).pose)
    }

    pub fn ordinary_proposal(&self, pose: Pose) -> Result<Option<Choice>, UnknownPose> {
        let before_movement = Self {
            met: None,
            animation_ends: None,
            ..*self
        };
        let proposed = Reading {
            moment: &before_movement,
            pose,
            situation: classify(pose)?,
        }
        .pad_chart();
        Ok(if proposed.chooses_anew(pose) {
            Some(proposed)
        } else {
            None
        })
    }

    pub(crate) fn choose(&self, pose: Pose, situation: &'static Situation) -> Choice {
        Reading {
            moment: self,
            pose,
            situation,
        }
        .choose()
    }
}

struct Reading<'a> {
    moment: &'a Moment,
    pose: Pose,
    situation: &'static Situation,
}

impl Reading<'_> {
    fn says(&self, a: &Row, b: &Row) -> Option<bool> {
        if a.beats.contains(&b.id) {
            return Some(true);
        }
        let clause = a.beats_unless.iter().find(|c| c.row == b.id)?;
        Some(!clause.unless.iter().any(|tests| self.fits(tests)))
    }

    fn beats(&self, a: &Row, b: &Row) -> bool {
        if let Some(a_wins) = self.says(a, b) {
            return a_wins;
        }
        if let Some(b_wins) = self.says(b, a) {
            return !b_wins;
        }
        rank(a) > rank(b)
    }

    fn passes(&self, test: &Test) -> bool {
        let (p, m) = (self.pose, self.moment);
        match *test {
            Test::Held(b) => seen(m.pad, p.facing).any(b),
            Test::Pressed(b) => seen(m.pressed, p.facing).any(b),
            Test::Not(t) => !self.passes(t),
            Test::Aimed(aims) => aims.contains(&p.aim),
            Test::Gun(gun) => p.gun == gun,
            Test::Faces(side) => Side::of(p.facing) == side,
            Test::Body(bodies) => bodies.contains(&p.body),
            Test::Action(actions) => actions.contains(&p.action),
            Test::Doing(doings) => doings.contains(&self.situation.doing),
            Test::Airborne => m.support == PoseSupport::Airborne,
            Test::With(items) => items.iter().any(|&i| m.items[i]),
            Test::Moving => m.speed != ZERO,
            Test::Met(met) => m.met == Some(met),
        }
    }

    fn fits(&self, tests: &[Test]) -> bool {
        tests.iter().all(|t| self.passes(t))
    }

    fn choice(&self, row: &Row, decided_by: Decider) -> Choice {
        let aim = row.next.aim.iter().find(|a| self.fits(a.when));
        let pose = row.next.pose_from(self.pose, aim.map(|a| a.aim));
        Choice {
            pose,
            effects: row.effects,
            aim_step: if pose.action == Action::Running
                && (pose != self.pose || row.aim_step == AimStep::StepsForward)
            {
                AimStep::StepsForward
            } else {
                AimStep::KeepsPlace
            },
            lower: row.next.lower,
            handed_over: AnimationHandover::NoHandover,
            decided_by,
        }
    }

    fn pad_chart(&self) -> Choice {
        let s = self.situation;
        let fit: Vec<&'static Row> = s.rows.iter().filter(|r| self.fits(r.needs)).collect();
        let won = fit
            .iter()
            .find(|row| !fit.iter().any(|other| self.beats(other, row)));
        match won {
            Some(row) if row.place == crate::movement::rows::RowPlace::Pad => {
                self.choice(row, Decider::PadRow)
            }
            Some(row) => self.choice(row, Decider::LastRow),
            None => self.choice(&s.last, Decider::LastRow),
        }
    }

    fn first(&self, rows: &'static [Row]) -> Option<&'static Row> {
        rows.iter().find(|r| self.fits(r.needs))
    }

    fn moves_choice(&self, pad_chart: Choice) -> Choice {
        let Some(row) = self.first(table::MOVES_MET) else {
            return pad_chart;
        };
        self.choice(row, Decider::MovesMet)
    }

    fn choose(&self) -> Choice {
        let pad_chart = self.pad_chart();
        let by_moves = self.moves_choice(pad_chart);
        if let Some(end) = self.moment.animation_ends
            && !gives_way(end, pad_chart.pose)
            && let Some(row) = self.first(table::ANIMATION_ENDS)
        {
            return Choice {
                aim_step: by_moves.aim_step,
                handed_over: AnimationHandover::HandedOver,
                ..self.choice(row, Decider::AnimationEnd)
            };
        }
        by_moves
    }
}
