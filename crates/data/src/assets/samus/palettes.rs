pub use types::{Beam, Set};

use crate::assets::art::RowColours;
use enum_map::EnumMap;
use types::suit::Suit;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BeamPalette {
    pub beams: Set<Beam>,
    pub palette: RowColours,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SamusPalettes {
    #[serde(with = "types::suit::rows")]
    pub suits: EnumMap<Suit, RowColours>,
    pub hurt: RowColours,
    pub cinematic_grey: RowColours,
    pub beams: Vec<BeamPalette>,
}

const fn black_suit(_: Suit) -> RowColours {
    RowColours::BLACK
}

impl Default for SamusPalettes {
    fn default() -> Self {
        Self {
            suits: EnumMap::from_fn(black_suit),
            hurt: RowColours::BLACK,
            cinematic_grey: RowColours::BLACK,
            beams: Vec::new(),
        }
    }
}
