use super::AdmissionFault;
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

#[derive(Debug)]
enum PoseRowsRefusal {
    Invalid,
}

impl std::fmt::Display for PoseRowsRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Invalid = self;
        formatter.write_str("invalid Samus movement pose content")
    }
}

impl TryFrom<PoseRows> for MovementContent {
    type Error = PoseRowsRefusal;

    fn try_from(rows: PoseRows) -> Result<Self, Self::Error> {
        Self::new(rows.poses).map_err(|_| PoseRowsRefusal::Invalid)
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

#[cfg(test)]
#[path = "tests/missing_selected_pose.rs"]
mod tests;
