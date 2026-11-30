use types::brightness::Brightness;
use types::{Facing, Pair, Palette, Px};

use crate::status_bar::StatusBarUp;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub place: Pair<Px>,
    pub facing: Facing,
    pub colours: Palette,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub status_bar_up: Option<StatusBarUp>,
    pub arrival: Option<Arrival>,
    pub brightness: Brightness,
    pub play_begins: bool,
}
