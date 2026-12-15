use crate::pose::ClipEnd;

use crate::appearance::clip::Instruction;
use crate::appearance::inputs::{AppearanceContent, Figure, MissingClip, clip_of};
use crate::appearance::state::{AppearanceState, RunDown};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum SpinTurn {
    #[default]
    NotFarEnough,
    FarEnough,
}

impl From<bool> for SpinTurn {
    fn from(turned_far: bool) -> Self {
        if turned_far {
            Self::FarEnough
        } else {
            Self::NotFarEnough
        }
    }
}

impl From<SpinTurn> for bool {
    fn from(turn: SpinTurn) -> Self {
        turn == SpinTurn::FarEnough
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Ahead {
    pub end: Option<ClipEnd>,
    #[serde(rename = "turned_far")]
    pub spin_turn: SpinTurn,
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
            spin_turn: SpinTurn::from(matches!(clip.kick, Some(kick) if playhead.step >= kick)),
        })
    }
}
