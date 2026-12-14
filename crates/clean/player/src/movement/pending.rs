use crate::movement::chart::{Choice, Moment};
use crate::movement::situation::UnknownPose;
use crate::pose::Pose;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PendingProposal {
    entry: Pose,
    moment: Moment,
}

impl PendingProposal {
    pub(crate) const fn new(entry: Pose, moment: Moment) -> Self {
        Self { entry, moment }
    }

    #[must_use]
    pub const fn entry(&self) -> Pose {
        self.entry
    }

    pub fn proposal(&self) -> Result<Option<Choice>, UnknownPose> {
        self.moment.ordinary_proposal(self.entry)
    }
}
