use super::{body::Clips, map};
use crate::assets::registry::{Names, Registered, Registry};
use player::appearance::{BodyLook, Figure, Hold, Step};
use player::pose::{Action, Aim, Body, Gun, Legs, Pose, Sprite};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use types::Facing;

pub const FIGURES: Registry<Figure> = {
    let registry = Registry::new(&[
        Registered {
            key: still_figure(Body::Upright, Facing::Right),
            name: "samus.standing.right",
        },
        Registered {
            key: still_figure(Body::Upright, Facing::Left),
            name: "samus.standing.left",
        },
        Registered {
            key: still_figure(Body::Crouched, Facing::Right),
            name: "samus.crouching.right",
        },
        Registered {
            key: still_figure(Body::Crouched, Facing::Left),
            name: "samus.crouching.left",
        },
    ]);
    assert!(
        matches!(registry.names(), Names::Unique),
        "duplicate registry name"
    );
    registry
};

const fn still_figure(body: Body, facing: Facing) -> Figure {
    Figure {
        sprite: Sprite::Plain,
        pose: Pose {
            body,
            facing,
            action: Action::Still,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
    }
}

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

struct ResolvedStep {
    look: BodyLook,
    hold: Hold,
}

impl NamedStep {
    fn resolve(&self, clips: &Clips) -> Result<ResolvedStep, Fault> {
        let figure = FIGURES
            .id(&self.figure)
            .ok_or_else(|| Fault::UnknownFigure(self.figure.clone()))?;
        let look = BodyLook {
            figure,
            step: self.step,
        };
        let clip = clips.get(figure).ok_or(Fault::NoAppearance)?;
        let _ = clip
            .at(self.step)
            .ok_or_else(|| Fault::MissingStep(self.clone()))?;
        let hold = clip
            .hold(self.step)
            .ok_or_else(|| Fault::ControlStep(self.clone()))?;

        match clips.frame(look) {
            Some(player::appearance::MountedFrame {
                picture: Some(_),
                tiles: Some(_),
                ..
            }) => Ok(ResolvedStep { look, hold }),
            _ => Err(Fault::MissingPicture(self.clone())),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pictures(HashMap<BodyLook, BodyLook>);

impl Pictures {
    pub fn resolve(clips: &Clips, pack: Option<&Pack>) -> Result<Self, Fault> {
        let Some(available) = pack else {
            return Ok(Self::default());
        };
        if available.name.trim().is_empty() || available.replacements.is_empty() {
            Err(Fault::EmptyPack)
        } else {
            Self::from_replacements(clips, available)
        }
    }

    fn from_replacements(clips: &Clips, available: &Pack) -> Result<Self, Fault> {
        available
            .replacements
            .iter()
            .try_fold(Self::default(), |held, change| held.inserted(clips, change))
    }

    fn inserted(self, clips: &Clips, change: &Replacement) -> Result<Self, Fault> {
        let ResolvedStep { look: target, hold } = change.target.resolve(clips)?;
        if hold.get() == change.hold {
            self.inserted_new(clips, change, target)
        } else {
            Err(Fault::ChangedHold(change.target.clone()))
        }
    }

    fn inserted_new(
        mut self,
        clips: &Clips,
        change: &Replacement,
        target: BodyLook,
    ) -> Result<Self, Fault> {
        match self.0.entry(target) {
            Entry::Occupied(_) => Err(Fault::Duplicate(change.target.clone())),
            Entry::Vacant(slot) => {
                let picture = change.picture.resolve(clips)?.look;
                let _ = slot.insert(picture);
                Ok(self)
            }
        }
    }

    #[must_use]
    pub fn shown(&self, look: BodyLook) -> BodyLook {
        let base = BodyLook {
            figure: map::shown_figure(look.figure),
            ..look
        };
        self.0.get(&base).copied().unwrap_or(look)
    }
}
