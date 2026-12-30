use serde::{Deserialize, Serialize};
use types::Look;

use crate::grid::Grid;

pub type MapCellSet = Grid<types::Membership, 64, 32>;

pub type MapPictures = Grid<Look, 66, 32>;

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct SamusMap {
    pub pictures: MapPictures,
    pub charted: MapCellSet,
}
