use crate::pose::ClipEnd;

use crate::appearance::inputs::{AppearanceContent, Figure, MissingClip, clip_of};
use crate::appearance::state::Appearance;
use types::program;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum SpinTurn {
    #[default]
    NotFarEnough,
    FarEnough,
}

types::stored_choice!(SpinTurn, false => NotFarEnough, true => FarEnough);

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Ahead {
    pub end: Option<ClipEnd>,
    #[serde(rename = "turned_far")]
    pub spin_turn: SpinTurn,
}

impl Ahead {
    pub fn of(
        state: &Appearance,
        figure: Figure,
        content: &impl AppearanceContent,
    ) -> Result<Self, MissingClip> {
        let clip = clip_of(content, figure)?;
        let progress = state.animation.progress;
        let end = match progress.due_successor().and_then(|step| clip.at(step)) {
            Some(program::Step::Family(control)) => control.end(),
            _ => None,
        };
        Ok(Self {
            end,
            spin_turn: SpinTurn::from(
                matches!(clip.marks.kick, Some(kick) if progress.step() >= kick),
            ),
        })
    }
}
