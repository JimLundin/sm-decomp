pub use types::{Beam, Set};

use crate::assets::art::RowColours;
use enum_map::EnumMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use types::suit::{Rows, Suit};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeamPalette {
    pub beams: Set<Beam>,
    pub palette: RowColours,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SamusPalettes {
    pub suits: EnumMap<Suit, RowColours>,
    pub hurt: RowColours,
    pub cinematic_grey: RowColours,
    pub beams: Vec<BeamPalette>,
}

#[derive(Serialize)]
struct ShownPalettes<'palettes> {
    suits: Rows<&'palettes RowColours>,
    hurt: &'palettes RowColours,
    cinematic_grey: &'palettes RowColours,
    beams: &'palettes [BeamPalette],
}

#[derive(Deserialize)]
struct SavedPalettes {
    suits: Rows<RowColours>,
    hurt: RowColours,
    cinematic_grey: RowColours,
    beams: Vec<BeamPalette>,
}

impl Serialize for SamusPalettes {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ShownPalettes {
            suits: Rows::of(&self.suits),
            hurt: &self.hurt,
            cinematic_grey: &self.cinematic_grey,
            beams: &self.beams,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for SamusPalettes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let SavedPalettes {
            suits,
            hurt,
            cinematic_grey,
            beams,
        } = SavedPalettes::deserialize(deserializer)?;
        Ok(Self {
            suits: suits.into_map(),
            hurt,
            cinematic_grey,
            beams,
        })
    }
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
