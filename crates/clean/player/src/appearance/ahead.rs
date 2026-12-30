use crate::pose::ClipEnd;

use crate::appearance::inputs::{AppearanceContent, Figure, MissingClip};
use crate::appearance::state::Appearance;
use types::program;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpinTurn {
    NotFarEnough,
    FarEnough,
}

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
        content: &AppearanceContent<'_>,
    ) -> Result<Self, MissingClip> {
        let clip = content.clip_of(figure)?;
        let progress = state.animation.progress;
        let end = match progress.due_successor().and_then(|step| clip.at(step)) {
            Some(program::Step::Family(control)) => control.end(),
            _ => None,
        };
        Ok(Self {
            end,
            spin_turn: if matches!(clip.marks.kick, Some(kick) if progress.step() >= kick) {
                SpinTurn::FarEnough
            } else {
                SpinTurn::NotFarEnough
            },
        })
    }
}
