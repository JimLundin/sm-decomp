pub use types::{Beam, Set};

use crate::assets::art::{BLACK_ROW, RowColours};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamPalette {
    pub beams: Set<Beam>,
    pub palette: RowColours,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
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

impl SamusPalettes {
    #[must_use]
    pub fn beam(&self, on: Set<Beam>) -> Option<&RowColours> {
        let mut on = on;
        on[Beam::Charge] = false;
        self.beams
            .iter()
            .find(|entry| entry.beams == on)
            .map(|entry| &entry.palette)
    }
}
