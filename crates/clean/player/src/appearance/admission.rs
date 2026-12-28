use types::program;

use crate::appearance::clip::{Clip, Control, Paces, Step};
use crate::appearance::inputs::Figure;
use crate::appearance::starting::{Start, possible_starts};
use crate::pose::{Action, Pose};

const SHORTEST_CLIP: usize = 2;
const LONGEST_CLIP: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Admitted,
    Refused,
}

impl Clip {
    #[must_use]
    pub fn admits(&self, figure: Figure, paces: &Paces) -> Admission {
        let rows = self.program().steps();
        if (SHORTEST_CLIP..=LONGEST_CLIP).contains(&rows.len())
            && self.shows_at(Step::FIRST)
            && matches!(rows.last(), Some(program::Step::Family(_)))
            && self.has_valid_starts(figure.pose)
            && self.has_valid_marks()
            && (0..rows.len()).all(|index| self.is_step_valid(index, figure.pose, paces))
        {
            Admission::Admitted
        } else {
            Admission::Refused
        }
    }

    fn is_step_valid(&self, index: usize, pose: Pose, paces: &Paces) -> bool {
        let Ok(position) = u8::try_from(index) else {
            return false;
        };
        let step = Step(position);
        match self.at(step) {
            Some(program::Step::Show { .. }) => pace_covers(pose, step, paces),
            Some(&program::Step::Family(control)) => self.admits_control(step, control, pose),
            Some(
                program::Step::Goto(_)
                | program::Step::Repeat { .. }
                | program::Step::Signal(_)
                | program::Step::Spawn(_)
                | program::Step::End,
            )
            | None => false,
        }
    }

    fn shows_at(&self, step: Step) -> bool {
        self.hold(step).is_some()
    }

    fn has_valid_starts(&self, pose: Pose) -> bool {
        possible_starts(pose).all(|start| match start {
            Start::At(step) => self.shows_at(step),
            Start::Kept => true,
        })
    }

    fn has_valid_marks(&self) -> bool {
        (match self.marks.kick {
            None => true,
            Some(step) => {
                step.before().is_some()
                    && matches!(
                        self.at(step),
                        Some(program::Step::Show { .. } | program::Step::Family(Control::Again(_)))
                    )
            }
        }) && self
            .marks
            .fast_fall
            .into_iter()
            .chain(self.marks.rising)
            .chain(self.marks.contacts.iter().copied())
            .all(|step| self.shows_at(step))
    }

    fn admits_control(&self, position: Step, control: Control, pose: Pose) -> bool {
        match control {
            Control::Rest | Control::Breathe => {
                position.next().and_then(|step| self.hold(step)).is_some()
            }
            Control::Again(step) => self.shows_at(step),
            Control::Branch(branch) => branch.shown_in(self),
            Control::End | Control::EndUnlessJump => self.admits_end(pose),
        }
    }

    fn admits_end(&self, pose: Pose) -> bool {
        self.marks.kick.is_none()
            && self.marks.fast_fall.is_none()
            && self.marks.rising.is_none()
            && !pose.is_standing_unaimed()
            && !possible_starts(pose).any(|start| matches!(start, Start::Kept))
    }
}

fn pace_covers(pose: Pose, step: Step, paces: &Paces) -> bool {
    pose.action != Action::Running
        || std::iter::once(&paces.plain)
            .chain(paces.boosted.values())
            .all(|pace| pace.hold(step).is_some())
}
