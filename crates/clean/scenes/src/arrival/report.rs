use render::Palette;
use render::light::ScreenLight;
use types::{Facing, Pair, Px};

use crate::arrival::state::ArrivalStage;
use crate::arrival::status_bar::StatusBarUp;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub place: Pair<Px>,
    pub facing: Facing,
    pub colours: Palette,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrivalReport {
    pub status_bar_up: Option<StatusBarUp>,
    pub arrival: Option<Arrival>,
    pub brightness: ScreenLight,
    pub stage: ArrivalStage,
}

impl ArrivalReport {
    #[must_use]
    pub const fn is_play_beginning(&self) -> bool {
        matches!(self.stage, ArrivalStage::Playing)
    }
}
