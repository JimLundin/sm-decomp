use crate::pose::ClipEnd;

use crate::appearance::clip::Instruction;
use crate::appearance::inputs::{AppearanceContent, Figure, MissingClip, clip_of};
use crate::appearance::state::{AppearanceState, RunDown};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Ahead {
    pub end: Option<ClipEnd>,
    pub turned_far: bool,
}

impl Ahead {
    pub fn of(
        state: &AppearanceState,
        figure: Figure,
        content: &impl AppearanceContent,
    ) -> Result<Self, MissingClip> {
        let clip = clip_of(content, figure)?;
        let playhead = state.animation.playhead;
        let end = match playhead.run_down(clip) {
            RunDown::MovesOn(_, Instruction::Control(control)) => control.end(),
            RunDown::MovesOn(_, Instruction::Show(_)) | RunDown::Stays(_) => None,
        };
        Ok(Self {
            end,
            turned_far: matches!(clip.kick, Some(kick) if playhead.step >= kick),
        })
    }
}
