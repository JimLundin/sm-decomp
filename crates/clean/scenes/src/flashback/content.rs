use render::RowColours;
use serde::{Deserialize, Serialize};
use types::program::clip::Clip;
use types::program::{Program, Step, StepIndex};

use crate::flashback::state::ClipImage;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterContent {
    pub normal_palette: RowColours,
    pub brain: Program<Clip<ClipImage>>,
    pub ring: Program<Clip<RingLook>>,
    pub small_burst: Program<Clip<Option<ClipImage>>>,
    pub large_burst: Program<Clip<Option<ClipImage>>>,
}

fn is_looping_show(steps: &[Step<Clip<ClipImage>>]) -> bool {
    matches!(steps.last(), Some(Step::Goto(StepIndex(0))))
        && steps.len() > 1
        && steps
            .iter()
            .rev()
            .skip(1)
            .all(|step| matches!(step, Step::Show { .. }))
}

impl EncounterContent {
    #[must_use]
    pub fn can_accept_brain(&self) -> bool {
        is_looping_show(self.brain.steps())
    }

    pub(super) const fn burst(&self, size: BurstSize) -> &Program<Clip<Option<ClipImage>>> {
        match size {
            BurstSize::Small => &self.small_burst,
            BurstSize::Large => &self.large_burst,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum BurstSize {
    Small,
    Large,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RingLook {
    pub image: ClipImage,
    pub motion: RingMotion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RingMotion {
    Forming,
    Moving,
}
