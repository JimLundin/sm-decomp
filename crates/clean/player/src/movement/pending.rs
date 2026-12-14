use crate::movement::chart::{Choice, Moment};
use crate::movement::samus::Samus;
use crate::movement::situation::UnknownPose;
use crate::pose::Pose;
use types::{Buttons, Item, Set};

/// An ordinary proposal left for movement's resolver (`PadChart`).
///
/// It keeps the pose she entered the turn in and the moment the pad chart read. The proposal,
/// its effects and its forward step are the pad chart's answer to that entry, so keeping the
/// entry keeps them, and nothing of hers has changed by them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PendingProposal {
    entry: Pose,
    moment: Moment,
}

impl PendingProposal {
    /// The pose she entered the turn in, which the proposal was read from.
    #[must_use]
    pub const fn entry(&self) -> Pose {
        self.entry
    }

    /// The proposal itself, with its effects and forward step, as the pad chart gave it.
    ///
    /// # Errors
    ///
    /// The entry pose has no situation in the pad chart, which only a restored State not
    /// written by movement can hold.
    pub fn proposal(&self) -> Result<Option<Choice>, UnknownPose> {
        self.moment.ordinary_proposal(self.entry)
    }
}

impl Samus {
    /// The discovery release (`PadChart`): read the ordinary proposal from her entry pose, a
    /// neutral pad, the items and her horizontal speed, and keep it pending in her movement
    /// State. Movement's resolver doesn't run, so its effects and forward step stay unapplied
    /// and her pose, motion and choice history hold. A pose kept with no proposal leaves any
    /// earlier pending proposal in place.
    ///
    /// # Errors
    ///
    /// Her pose has no situation in the pad chart; nothing of hers changes.
    pub fn hold_ordinary_proposal(
        &mut self,
        items: Set<Item>,
    ) -> Result<Option<Choice>, UnknownPose> {
        let moment = Moment {
            pad: Buttons::default(),
            pressed: Buttons::default(),
            items,
            animation_ends: None,
            speed: self.run.speed,
            airborne: !self.vertical.on_ground(),
            met: None,
        };
        let proposal = moment.ordinary_proposal(self.pose)?;
        if proposal.is_some() {
            self.pending_proposal = Some(PendingProposal {
                entry: self.pose,
                moment,
            });
        }
        Ok(proposal)
    }
}
