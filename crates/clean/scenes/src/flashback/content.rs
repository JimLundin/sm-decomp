use render::RowColours;
use serde::{Deserialize, Serialize};
use types::program::Program;
use types::program::clip::Clip;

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

impl EncounterContent {
    pub(super) const fn burst(&self, size: BurstSize) -> &Program<Clip<Option<ClipImage>>> {
        match size {
            BurstSize::Small => &self.small_burst,
            BurstSize::Large => &self.large_burst,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
