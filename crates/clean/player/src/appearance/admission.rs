use types::program;

use crate::appearance::clip::{Branch, Clip, Control, Paces, Step};
use crate::appearance::inputs::Figure;
use crate::appearance::starting::{Start, possible_starts};
use crate::pose::{Action, Pose};

const SHORTEST_CLIP: usize = 2;
const LONGEST_CLIP: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipRefusal {
    Length,
    FirstRow,
    LastRow,
    Start(Step),
    Mark(Step),
    Row(Step),
    Pace(Step),
}

impl Clip {
    pub fn admission(&self, figure: Figure, paces: &Paces) -> Result<(), ClipRefusal> {
        let rows = self.program().steps();
        if (SHORTEST_CLIP..=LONGEST_CLIP).contains(&rows.len()) {
            Ok(())
        } else {
            Err(ClipRefusal::Length)
        }?;
        self.show_admission(Step::FIRST, ClipRefusal::FirstRow)?;
        match rows.last() {
            Some(program::Step::Family(_)) => Ok(()),
            _ => Err(ClipRefusal::LastRow),
        }?;
        self.start_admission(figure.pose)?;
        self.mark_admission()?;
        for step in (0..=u8::MAX).map(Step).take(rows.len()) {
            self.row_admission(step, figure.pose, paces)?;
        }
        Ok(())
    }

    fn row_admission(&self, step: Step, pose: Pose, paces: &Paces) -> Result<(), ClipRefusal> {
        match self.at(step) {
            Some(program::Step::Show { .. }) => pace_admission(pose, step, paces),
            Some(&program::Step::Family(control)) => self.control_admission(step, control, pose),
            Some(
                program::Step::Goto(_)
                | program::Step::Repeat { .. }
                | program::Step::Signal(_)
                | program::Step::Spawn(_)
                | program::Step::End,
            )
            | None => Err(ClipRefusal::Row(step)),
        }
    }

    fn show_admission(&self, step: Step, refusal: ClipRefusal) -> Result<(), ClipRefusal> {
        match self.hold(step) {
            Some(_) => Ok(()),
            None => Err(refusal),
        }
    }

    fn start_admission(&self, pose: Pose) -> Result<(), ClipRefusal> {
        for start in possible_starts(pose) {
            match start {
                Start::At(step) => self.show_admission(step, ClipRefusal::Start(step)),
                Start::Kept => Ok(()),
            }?;
        }
        Ok(())
    }

    fn mark_admission(&self) -> Result<(), ClipRefusal> {
        match self.marks.kick {
            None => Ok(()),
            Some(step) => self.kick_admission(step),
        }?;
        let shown = self.marks.fast_fall.into_iter().chain(self.marks.rising);
        for step in shown.chain(self.marks.contacts.iter().copied()) {
            self.show_admission(step, ClipRefusal::Mark(step))?;
        }
        Ok(())
    }

    fn kick_admission(&self, step: Step) -> Result<(), ClipRefusal> {
        if step.before().is_some()
            && matches!(
                self.at(step),
                Some(program::Step::Show { .. } | program::Step::Family(Control::Again(_)))
            )
        {
            Ok(())
        } else {
            Err(ClipRefusal::Mark(step))
        }
    }

    fn control_admission(
        &self,
        position: Step,
        control: Control,
        pose: Pose,
    ) -> Result<(), ClipRefusal> {
        let refused = ClipRefusal::Row(position);
        match control {
            Control::Rest | Control::Breathe => match position.next() {
                Some(step) => self.show_admission(step, refused),
                None => Err(refused),
            },
            Control::Again(step) => self.show_admission(step, refused),
            Control::Branch(branch) => self.branch_admission(branch, refused),
            Control::End | Control::EndUnlessJump => self.end_admission(pose, refused),
        }
    }

    fn branch_admission(&self, branch: Branch, refused: ClipRefusal) -> Result<(), ClipRefusal> {
        if branch.is_shown_in(self) {
            Ok(())
        } else {
            Err(refused)
        }
    }

    fn end_admission(&self, pose: Pose, refused: ClipRefusal) -> Result<(), ClipRefusal> {
        if self.marks.kick.is_none()
            && self.marks.fast_fall.is_none()
            && self.marks.rising.is_none()
            && !pose.is_standing_unaimed()
            && !possible_starts(pose)
                .iter()
                .any(|start| matches!(start, Start::Kept))
        {
            Ok(())
        } else {
            Err(refused)
        }
    }
}

fn pace_admission(pose: Pose, step: Step, paces: &Paces) -> Result<(), ClipRefusal> {
    if pose.action == Action::Running {
        for pace in std::iter::once(&paces.plain).chain(paces.boosted.values()) {
            match pace.hold(step) {
                Some(_) => Ok(()),
                None => Err(ClipRefusal::Pace(step)),
            }?;
        }
    }
    Ok(())
}
