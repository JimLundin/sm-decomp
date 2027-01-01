use super::{AdmissionFault, Content, Rules, SceneContent, played};
use crate::exact::checkpoint_identity::Identity;
use data::assets::samus::{MovementPoses, PoseContent, PoseContentFault};
use player::pose::Pose;
use types::Radius;
use types::weapons::FiringDirection;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "PoseRows")]
pub struct MovementContent {
    poses: MovementPoses,
}

#[derive(serde::Deserialize)]
struct PoseRows {
    poses: Vec<PoseContent>,
}

#[derive(Debug, thiserror::Error)]
enum PoseRowsError {
    #[error("invalid Samus movement pose content")]
    Invalid,
}

impl TryFrom<PoseRows> for MovementContent {
    type Error = PoseRowsError;

    fn try_from(rows: PoseRows) -> Result<Self, Self::Error> {
        Self::new(rows.poses).map_err(|_| PoseRowsError::Invalid)
    }
}

const fn pose_fault(fault: PoseContentFault) -> AdmissionFault {
    match fault {
        PoseContentFault::Conflicting(pose) => AdmissionFault::ConflictingPose(pose),
        PoseContentFault::Missing(pose) => AdmissionFault::MissingPose(pose),
    }
}

impl MovementContent {
    pub fn from_cartridge(assets: &data::assets::Content) -> Result<Self, AdmissionFault> {
        Self::new(assets.samus_poses.clone())
    }

    pub fn new(poses: Vec<PoseContent>) -> Result<Self, AdmissionFault> {
        let movement_poses = MovementPoses::new(poses).map_err(pose_fault)?;
        let content = Self {
            poses: movement_poses,
        };
        content.validate()?;
        Ok(content)
    }

    pub(super) fn validate(&self) -> Result<(), AdmissionFault> {
        self.poses.require_cartridge_poses().map_err(pose_fault)
    }

    #[cfg(test)]
    pub(crate) fn unread() -> Self {
        Self {
            poses: MovementPoses::default(),
        }
    }

    #[must_use]
    pub fn radius(&self, pose: Pose) -> Option<Radius> {
        self.pose(pose).map(|entry| entry.radius)
    }

    #[must_use]
    pub fn cannon_heading(&self, pose: Pose) -> Option<FiringDirection> {
        self.pose(pose).and_then(|entry| entry.cannon_heading)
    }

    pub(super) fn pose(&self, pose: Pose) -> Option<&PoseContent> {
        self.poses.get(pose)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Context {
    pub content: super::Content,
    pub rules: super::Rules,
    pub identity: Identity,
}

pub(super) struct SceneInputs {
    pub content: Content,
    pub rules: Rules,
}

impl SceneInputs {
    pub(super) fn station(content: Box<played::Content>, rules: played::Rules) -> Self {
        Self {
            content: Content {
                scene: Some(SceneContent::Played(content)),
                ..Content::default()
            },
            rules: Rules {
                played: Some(rules),
                ..Rules::default()
            },
        }
    }

    pub(super) fn context(self) -> Result<Context, AdmissionFault> {
        let identity = Identity::new(&self.content, &self.rules)?;
        Ok(Context {
            content: self.content,
            rules: self.rules,
            identity,
        })
    }
}

impl Context {
    pub(super) fn for_scene(
        &self,
        next: SceneInputs,
        departure: played::departure::Rules,
    ) -> Result<Self, AdmissionFault> {
        let content = &self.content;
        let rules = &self.rules;
        SceneInputs {
            content: Content {
                movement: content.movement.clone(),
                appearance: content.appearance.clone(),
                audio: content.audio.clone(),
                projectiles: content.projectiles.clone(),
                authored: content.authored.clone(),
                scene: next.content.scene,
            },
            rules: Rules {
                movement: rules.movement.clone(),
                appearance: rules.appearance.clone(),
                camera: rules.camera,
                progress: rules.progress.clone(),
                projectiles: rules.projectiles,
                door_contacts: rules.door_contacts.clone(),
                zebes: rules.zebes,
                departure,
                ..next.rules
            },
        }
        .context()
    }

    pub(super) fn admit(
        self,
        state: Box<crate::State<flow::modes::OpeningMusicState>>,
        selection: super::systems::Selection,
    ) -> Result<super::Production, AdmissionFault> {
        super::systems::validate(&state, selection, &self.content, &self.rules)?;
        self.admit_validated(state, selection)
    }

    pub(super) fn admit_validated(
        mut self,
        state: Box<crate::State<flow::modes::OpeningMusicState>>,
        selection: super::Selection,
    ) -> Result<super::Production, AdmissionFault> {
        Ok(super::Production {
            admitted: super::systems::Admitted::new(state, selection, &mut self)?,
            journey: None,
            context: Box::new(self),
        })
    }
}

#[cfg(test)]
mod tests;
