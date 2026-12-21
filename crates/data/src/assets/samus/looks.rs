use super::{body::Clips, map};
use crate::assets::Registry;
use player::appearance::{BodyLook, Figure, Hold, Step};
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use serde::{Deserialize, Serialize};
use types::Facing;

pub const FIGURES: Registry<Figure> = Registry::new(
    &[
        "samus.standing.right",
        "samus.standing.left",
        "samus.crouching.right",
        "samus.crouching.left",
    ],
    |index| Figure {
        sprite: Sprite::Plain,
        pose: Pose {
            body: if index < 2 {
                Body::Upright
            } else {
                Body::Crouched
            },
            facing: if index.is_multiple_of(2) {
                Facing::Right
            } else {
                Facing::Left
            },
            action: Action::Still,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
    },
);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedStep {
    pub figure: String,
    pub step: Step,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replacement {
    pub target: NamedStep,
    pub hold: u8,
    pub picture: NamedStep,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pack {
    pub name: String,
    pub replacements: Vec<Replacement>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    NoAppearance,
    EmptyPack,
    UnknownFigure(String),
    MissingStep(NamedStep),
    ControlStep(NamedStep),
    MissingPicture(NamedStep),
    Duplicate(NamedStep),
    ChangedHold(NamedStep),
}

impl NamedStep {
    fn resolve(&self, clips: &Clips) -> Result<(BodyLook, Hold), Fault> {
        let figure = FIGURES
            .id(&self.figure)
            .ok_or_else(|| Fault::UnknownFigure(self.figure.clone()))?;
        let look = BodyLook {
            figure,
            step: self.step,
        };
        let clip = clips.get(figure).ok_or(Fault::NoAppearance)?;
        clip.at(self.step)
            .ok_or_else(|| Fault::MissingStep(self.clone()))?;
        let hold = clip
            .hold(self.step)
            .ok_or_else(|| Fault::ControlStep(self.clone()))?;
        if !matches!(clips.frame(look), Some(frame) if frame.picture.is_some() && frame.tiles.is_some())
        {
            return Err(Fault::MissingPicture(self.clone()));
        }
        Ok((look, hold))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pictures(Vec<(BodyLook, BodyLook)>);

impl Pictures {
    pub fn resolve(clips: &Clips, pack: Option<&Pack>) -> Result<Self, Fault> {
        let Some(pack) = pack else {
            return Ok(Self::default());
        };
        if pack.name.trim().is_empty() || pack.replacements.is_empty() {
            return Err(Fault::EmptyPack);
        }
        let mut pictures = Self::default();
        for change in &pack.replacements {
            pictures.insert(clips, change)?;
        }
        Ok(pictures)
    }

    fn insert(&mut self, clips: &Clips, change: &Replacement) -> Result<(), Fault> {
        let (target, hold) = change.target.resolve(clips)?;
        if hold.get() != change.hold {
            return Err(Fault::ChangedHold(change.target.clone()));
        }
        if self.0.iter().any(|&(old, _)| old == target) {
            return Err(Fault::Duplicate(change.target.clone()));
        }
        let (picture, _) = change.picture.resolve(clips)?;
        self.0.push((target, picture));
        Ok(())
    }

    #[must_use]
    pub fn shown(&self, look: BodyLook) -> BodyLook {
        let base = BodyLook {
            figure: map::shown_figure(look.figure),
            ..look
        };
        match self.0.iter().find(|(target, _)| *target == base) {
            Some(&(_, picture)) => picture,
            None => look,
        }
    }
}
