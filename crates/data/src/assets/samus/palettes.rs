pub use types::{Beam, Set};

use crate::assets::art::{BLACK_ROW, RowColours};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Suits {
    pub power: RowColours,
    pub varia: RowColours,
    pub gravity: RowColours,
}

impl Default for Suits {
    fn default() -> Self {
        Self {
            power: BLACK_ROW,
            varia: BLACK_ROW,
            gravity: BLACK_ROW,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BeamPalette {
    pub beams: Set<Beam>,
    pub palette: RowColours,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SamusPalettes {
    pub suits: Suits,
    pub hurt: RowColours,
    pub cinematic_grey: RowColours,
    pub beams: Vec<BeamPalette>,
}

impl Default for SamusPalettes {
    fn default() -> Self {
        Self {
            suits: Suits::default(),
            hurt: BLACK_ROW,
            cinematic_grey: BLACK_ROW,
            beams: Vec::new(),
        }
    }
}
