pub(crate) mod table;
#[cfg(test)]
mod tests;

use crate::movement::rows::{
    AimStep, AnimationHandover, Beat, Effect, Met, Row, RowPlace, Situation, Test, seen,
};
use crate::movement::rules::Lowers;
use crate::movement::situation::{UnknownPose, classify};
use crate::pose::{Action, Aim, ClipEnd, Pose};
use core::cmp::Ordering;
use types::{Buttons, Fixed, Item, Set, Side, ZERO};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PoseSupport {
    Grounded,
    Airborne,
}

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
    pub fn is_new_choice(&self, had: Pose) -> bool {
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

fn is_jump_override(end: ClipEnd, pad_chart: Pose) -> bool {
    end == ClipEnd::EndUnlessJump
        && (matches!(
            (pad_chart.action, pad_chart.aim),
            (Action::TakingOff, Aim::Forward)
        ) || pad_chart.action == Action::Spinning)
}

enum PadRank {
    HeldOnly(usize),
    FreshPress(usize),
}

impl PadRank {
    fn compare(self, other: Self) -> Ordering {
        match (self, other) {
            (Self::HeldOnly(left), Self::HeldOnly(right))
            | (Self::FreshPress(left), Self::FreshPress(right)) => left.cmp(&right),
            (Self::HeldOnly(_), Self::FreshPress(_)) => Ordering::Less,
            (Self::FreshPress(_), Self::HeldOnly(_)) => Ordering::Greater,
        }
    }
}

fn rank(row: &Row) -> PadRank {
    let count = row
        .needs
        .iter()
        .filter(|test| matches!(test, Test::Held(_) | Test::Pressed(_)))
        .count();
    if row
        .needs
        .iter()
        .any(|test| matches!(test, Test::Pressed(_)))
    {
        PadRank::FreshPress(count)
    } else {
        PadRank::HeldOnly(count)
    }
}

impl Moment {
    pub fn next_pose(&self, pose: Pose) -> Result<Pose, UnknownPose> {
        Ok(self.choose(pose, classify(pose)?).pose)
    }

    pub fn ordinary_proposal(&self, pose: Pose) -> Result<Option<Choice>, UnknownPose> {
        let &current = self;
        let before_movement = Self {
            met: None,
            animation_ends: None,
            ..current
        };
        let proposed = Reading {
            moment: before_movement,
            pose,
            situation: classify(pose)?,
        }
        .pad_chart();
        Ok(if proposed.is_new_choice(pose) {
            Some(proposed)
        } else {
            None
        })
    }

    pub(crate) fn choose(self, pose: Pose, situation: &Situation) -> Choice {
        Reading {
            moment: self,
            pose,
            situation,
        }
        .choose()
    }
}

struct Reading<'chart> {
    moment: Moment,
    pose: Pose,
    situation: &'chart Situation,
}

impl Reading<'_> {
    fn precedence(&self, a: &Row, b: &Row) -> Ordering {
        if a.beats.contains(&b.id) {
            Ordering::Greater
        } else {
            self.unless_precedence(a, b)
        }
    }

    fn unless_precedence(&self, a: &Row, b: &Row) -> Ordering {
        match a.beats_unless.as_ref().filter(|clause| clause.row == b.id) {
            Some(clause) => self.beat_order(clause),
            None => Ordering::Equal,
        }
    }

    fn beat_order(&self, clause: &Beat) -> Ordering {
        if clause.unless.iter().any(|tests| self.is_match_for(tests)) {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    }

    fn has_priority(&self, a: &Row, b: &Row) -> bool {
        self.precedence(a, b)
            .then(self.precedence(b, a).reverse())
            .then(rank(a).compare(rank(b)))
            .is_gt()
    }

    fn is_test_met(&self, &test: &Test) -> bool {
        let pose = self.pose;
        let moment = self.moment;
        match test {
            Test::Held(b) => seen(moment.pad, pose.facing).has_any(b),
            Test::Pressed(b) => seen(moment.pressed, pose.facing).has_any(b),
            Test::Not(t) => !self.is_test_met(t),
            Test::Aimed(aims) => aims.contains(&pose.aim),
            Test::Gun(gun) => pose.gun == gun,
            Test::Faces(side) => Side::of(pose.facing) == side,
            Test::Body(bodies) => bodies.contains(&pose.body),
            Test::Action(actions) => actions.contains(&pose.action),
            Test::Doing(doings) => doings.contains(&self.situation.doing),
            Test::Airborne => moment.support == PoseSupport::Airborne,
            Test::With(items) => items.iter().any(|&i| moment.items.contains(i)),
            Test::Moving => moment.speed != ZERO,
            Test::Met(met) => moment.met == Some(met),
        }
    }

    fn is_match_for(&self, tests: &[Test]) -> bool {
        tests.iter().all(|t| self.is_test_met(t))
    }

    fn choice(&self, row: &Row, decided_by: Decider) -> Choice {
        let aim = row.next.aim.iter().find(|a| self.is_match_for(a.when));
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
        let fit: Vec<&Row> = s
            .rows
            .iter()
            .filter(|r| self.is_match_for(r.needs))
            .collect();
        let won = fit
            .iter()
            .find(|row| !fit.iter().any(|other| self.has_priority(other, row)));
        match won {
            Some(row) if row.place == RowPlace::Pad => self.choice(row, Decider::PadRow),
            Some(row) => self.choice(row, Decider::LastRow),
            None => self.choice(&s.last, Decider::LastRow),
        }
    }

    fn first<'rows>(&self, rows: &'rows [Row]) -> Option<&'rows Row> {
        rows.iter().find(|r| self.is_match_for(r.needs))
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
        match self.animation_end_row(pad_chart) {
            Some(row) => Choice {
                aim_step: by_moves.aim_step,
                handed_over: AnimationHandover::HandedOver,
                ..self.choice(row, Decider::AnimationEnd)
            },
            None => by_moves,
        }
    }

    fn animation_end_row(&self, pad_chart: Choice) -> Option<&Row> {
        self.moment
            .animation_ends
            .filter(|&end| !is_jump_override(end, pad_chart.pose))
            .and_then(|_| self.first(table::ANIMATION_ENDS))
    }
}
