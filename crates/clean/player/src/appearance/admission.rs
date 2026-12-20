use types::program;

use crate::appearance::clip::{Clip, Control, Paces, Step};
use crate::appearance::inputs::Figure;
use crate::appearance::starting::{Start, possible_starts};
use crate::pose::{Action, Pose};

const SHORTEST_CLIP: usize = 2;
const LONGEST_CLIP: usize = 256;

impl Clip {
    /// Checks the imported clip's rows, marks and required paces for one figure.
    ///
    /// A kept pose change can carry a position from a longer clip beyond this
    /// clip's final row. That position is valid saved progress and has no art here.
    #[must_use]
    pub fn admits(&self, figure: Figure, paces: &Paces) -> bool {
        let rows = &self.program().0;
        (SHORTEST_CLIP..=LONGEST_CLIP).contains(&rows.len())
            && self.shows_at(Step::FIRST)
            && matches!(rows.last(), Some(program::Step::Family(_)))
            && self.admits_starts(figure.pose)
            && self.admits_marks()
            && (0..=u8::MAX).zip(rows).all(|(position, row)| match row {
                program::Step::Show { .. } => pace_covers(figure.pose, Step(position), paces),
                program::Step::Family(control) => {
                    self.admits_control(Step(position), *control, figure.pose)
                }
                program::Step::Goto(_)
                | program::Step::Repeat { .. }
                | program::Step::Signal(_)
                | program::Step::Spawn(_)
                | program::Step::End => false,
            })
    }

    fn shows_at(&self, step: Step) -> bool {
        self.hold(step).is_some()
    }

    fn admits_starts(&self, pose: Pose) -> bool {
        possible_starts(pose).all(|start| match start {
            Start::At(step) => self.shows_at(step),
            Start::Kept => true,
        })
    }

    fn admits_marks(&self) -> bool {
        if let Some(step) = self.marks.kick
            && (step.before().is_none()
                || !matches!(
                    self.at(step),
                    Some(program::Step::Show { .. } | program::Step::Family(Control::Again(_)))
                ))
        {
            return false;
        }
        self.marks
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
            Control::Branch(branch) => [branch.spin, branch.space_jump, branch.screw_attack]
                .into_iter()
                .all(|step| self.shows_at(step)),
            Control::End | Control::EndUnlessJump => self.admits_end(pose),
        }
    }

    fn admits_end(&self, pose: Pose) -> bool {
        self.marks.kick.is_none()
            && self.marks.fast_fall.is_none()
            && self.marks.rising.is_none()
            && !pose.stands_unaimed()
            && !possible_starts(pose).any(|start| matches!(start, Start::Kept))
    }
}

fn pace_covers(pose: Pose, step: Step, paces: &Paces) -> bool {
    pose.action != Action::Running
        || std::iter::once(&paces.plain)
            .chain(paces.boosted.values())
            .all(|pace| pace.hold(step).is_some())
}
