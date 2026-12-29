use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CinematicView {
    MosaicPage,
    ShipWithSprites,
    SpritesOnly,
}
