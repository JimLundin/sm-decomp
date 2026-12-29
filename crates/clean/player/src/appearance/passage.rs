use sound::{EffectOccasion, EffectOffer};
use types::program;

use crate::appearance::body::{BodyContent, BodyDraw, BodyDrawing, MissingLook};
use crate::appearance::clip::{Branch, Clip, Control, Step};
use crate::appearance::flicker::OrdinaryBodyDraw;
use crate::appearance::inputs::{AppearanceContent, Figure};
use crate::appearance::progress::ClipProgress;
use crate::appearance::sounds::spin_cue;
use crate::equipment::Spin;
use crate::pose::{Action, Sprite};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageDrawing {
    pub body: BodyDrawing,
    pub flicker: OrdinaryBodyDraw,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageBodies {
    pub ordinary: Option<Vec<BodyDraw>>,
    pub held: Vec<BodyDraw>,
}

impl PassageDrawing {
    pub fn bodies(&self, content: &impl BodyContent) -> Result<PassageBodies, MissingLook> {
        let pieces = self.body.picture(content)?;
        Ok(PassageBodies {
            ordinary: if self.flicker.is_body_drawn() {
                Some(pieces.clone())
            } else {
                None
            },
            held: pieces,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PassageSpinOpportunity {
    Held,
    Restart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum PassageSpinRefusal {
    UnavailableWallJumpSections,
}

pub fn passage_spin_restart(
    opportunity: PassageSpinOpportunity,
    figure: Figure,
    progress: ClipProgress,
    content: &impl AppearanceContent,
) -> Result<Option<EffectOffer>, PassageSpinRefusal> {
    if opportunity == PassageSpinOpportunity::Held {
        Ok(None)
    } else {
        let restart = match (figure.pose.action, figure.sprite) {
            (Action::Spinning, Sprite::SpaceJump) => Some(Spin::SpaceJump),
            (Action::Spinning, Sprite::ScrewAttack) => Some(Spin::ScrewAttack),
            (Action::Spinning, Sprite::Plain | Sprite::OtherSuit) => Some(Spin::Plain),
            (Action::WallJumping, _) => Some(wall_jump_spin(content.clip(&figure), progress)?),
            _ => None,
        };
        Ok(
            restart
                .map(|spin| EffectOffer::new(spin_cue(spin), EffectOccasion::PassageSpinRestart)),
        )
    }
}

fn wall_jump_spin(clip: Option<&Clip>, progress: ClipProgress) -> Result<Spin, PassageSpinRefusal> {
    let refusal = PassageSpinRefusal::UnavailableWallJumpSections;
    let selected = clip.ok_or(refusal)?;
    let branch = wall_jump_sections(selected).ok_or(refusal)?;
    let step = progress.step();
    let spin = if step < branch.space_jump {
        Spin::Plain
    } else {
        later_spin(branch, step)
    };
    Ok(spin)
}

fn later_spin(branch: Branch, step: Step) -> Spin {
    if step < branch.screw_attack {
        Spin::SpaceJump
    } else {
        Spin::ScrewAttack
    }
}

const fn branch_of(
    row: &program::Step<crate::appearance::clip::AppearanceProgram>,
) -> Option<Branch> {
    let &program::Step::Family(Control::Branch(branch)) = row else {
        return None;
    };
    Some(branch)
}

fn wall_jump_sections(clip: &Clip) -> Option<Branch> {
    let mut branches = clip.program().steps().iter().filter_map(branch_of);
    let branch = branches.next()?;
    if branch.spin < branch.space_jump
        && branch.space_jump < branch.screw_attack
        && branch.is_shown_in(clip)
        && branches.all(|other| other == branch)
    {
        Some(branch)
    } else {
        None
    }
}
