use super::AdmissionFault;
use crate::exact::checkpoint_identity::Identity;
use data::assets::samus::{PoseContent, PoseContentFault};
use player::pose::Pose;
use types::Radius;
use types::weapons::FiringDirection;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MovementContent {
    poses: Vec<PoseContent>,
}

impl MovementContent {
    pub fn from_cartridge(assets: &data::assets::Content) -> Result<Self, AdmissionFault> {
        Self::new(assets.samus_poses.clone())
    }

    pub fn new(poses: Vec<PoseContent>) -> Result<Self, AdmissionFault> {
        let content = Self { poses };
        content.validate()?;
        Ok(content)
    }

    pub(super) fn validate(&self) -> Result<(), AdmissionFault> {
        PoseContent::validate(&self.poses).map_err(|fault| match fault {
            PoseContentFault::Conflicting(pose) => AdmissionFault::ConflictingPose(pose),
            PoseContentFault::Missing(pose) => AdmissionFault::MissingPose(pose),
        })
    }

    #[cfg(test)]
    pub(crate) const fn unread() -> Self {
        Self { poses: Vec::new() }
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
        PoseContent::select(&self.poses, pose)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Context {
    pub content: super::Content,
    pub rules: super::Rules,
    pub identity: Identity,
}

#[cfg(test)]
#[path = "tests/missing_selected_pose.rs"]
mod tests;
